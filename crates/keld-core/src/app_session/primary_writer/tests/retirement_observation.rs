//! Same-position observations cannot turn an unknown or released outcome into Written.
use super::*;

fn complete_actual_record(writer: &PrimaryWriter, outcome: WriteCompletion) {
    let (position, packet) = writer
        .shared
        .state
        .lock()
        .expect("same fixed queue")
        .dequeue()
        .expect("actual dequeue")
        .expect("admitted packet");
    drop(packet);
    writer
        .shared
        .state
        .lock()
        .expect("same completion owner")
        .complete(position, outcome);
    writer.shared.changed.notify_all();
}

#[test]
fn retirement_observation_preserves_unknown_and_written_without_releasing_receipt() {
    let (router, _peer, _owner, _windows) = initial_ready_router_with_window_loop();
    let link = target(&router);
    let writer = PrimaryWriter::new(router.window_commands.clone());
    for outcome in [WriteCompletion::OutcomeUnknown, WriteCompletion::Written] {
        let receipt = send(frame(&writer, &link, &[1, 2, 3]));
        let observed = receipt.observation();
        complete_actual_record(&writer, outcome);
        assert_eq!(
            observed.wait_quiesced_result().expect("actual quiescence"),
            Some(outcome)
        );
        assert_eq!(
            receipt.poll().expect("same receipt retained"),
            Some(outcome)
        );
        assert_eq!(
            count(&writer),
            1,
            "an observation cannot release the unique receipt"
        );
        drop(receipt);
        assert_eq!(count(&writer), 0);
        assert_eq!(
            observed.wait_quiesced_result().expect("released record"),
            None
        );
    }
}

#[test]
fn released_old_observation_cannot_read_a_reused_positions_written_result() {
    let (router, _peer, _owner, _windows) = initial_ready_router_with_window_loop();
    let link = target(&router);
    let writer = PrimaryWriter::new(router.window_commands.clone());
    let old = send(frame(&writer, &link, &[1]));
    let observed = old.observation();
    complete_actual_record(&writer, WriteCompletion::OutcomeUnknown);
    drop(old);
    let successor = send(frame(&writer, &link, &[2]));
    complete_actual_record(&writer, WriteCompletion::Written);
    assert_eq!(
        observed
            .wait_quiesced_result()
            .expect("old serial quiesced"),
        None,
        "no current or successor completion may stand in for the old source"
    );
    assert_eq!(
        successor.poll().expect("actual new receipt"),
        Some(WriteCompletion::Written)
    );
    drop(successor);
    assert_eq!(count(&writer), 0);
}
#[test]
fn direct_retirement_keeps_original_pipe_and_charge_until_its_owner_wakes() {
    let (mut router, mut peer, commands, _windows) = initial_ready_router_with_window_loop();
    let link = target(&router);
    let (writer, mut worker) = PrimaryWriterWorker::start(router.clone()).expect("writer");
    router.primary_writer = Some(writer.clone());
    router
        .current
        .lock()
        .expect("current")
        .as_mut()
        .expect("original")
        .writer_link = Some(Arc::clone(&link));
    let (held, resume) = writer.hold_next_dequeue_for_test();
    let receipt = send(frame(&writer, &link, &[7]));
    held.recv_timeout(Duration::from_secs(3))
        .expect("writer holds original frame");

    assert!(
        router
            .start_direct_retirement(1)
            .expect("canonical retirement cut")
            .is_pending()
    );
    assert!(!router.is_current(1));
    assert!(
        router
            .service_direct_retirement()
            .expect("pending physical completion")
            .is_pending()
    );
    assert_eq!(count(&writer), 1);

    resume.send(()).expect("release original write");
    assert_eq!(
        keld_ipc::link::read_frame(&mut peer)
            .expect("original receives admitted frame")
            .1,
        [7]
    );
    assert!(matches!(
        commands.recv_timeout(Duration::from_secs(3)),
        Ok(super::super::super::DirectPrimaryOwnerCommand::RetirementProgress)
    ));
    assert!(
        router
            .service_direct_retirement()
            .expect("finish physical retirement")
            .is_ready()
    );
    assert_eq!(
        receipt
            .poll()
            .expect("source still owns charged completion"),
        Some(WriteCompletion::Written)
    );
    drop(receipt);
    worker.stop_and_join().expect("join writer");
}

#[test]
fn router_shutdown_waits_for_retired_terminal_before_closing_the_writer() {
    let (mut handle, mut peer, _commands, _windows) = initial_ready_router_with_window_loop();
    let link = target(&handle);
    let (writer, worker) = PrimaryWriterWorker::start(handle.clone()).expect("physical writer");
    handle.primary_writer = Some(writer.clone());
    let quit = CorrelationId(53);
    {
        let mut current = handle.current.lock().expect("original");
        let active = current.as_mut().expect("original generation");
        active.writer_link = Some(link);
        active.pending_quit = Some(quit);
    }
    let (held, resume) = writer.hold_next_dequeue_for_test();
    assert!(
        handle
            .start_direct_retirement(1)
            .expect("revoked event")
            .is_pending()
    );
    held.recv_timeout(Duration::from_secs(3))
        .expect("dequeued pending Quit terminal");
    let (waiting, joined) = mpsc::sync_channel(1);
    writer
        .shared
        .state
        .lock()
        .expect("observation fixture")
        .quiescence_wait_observer = Some(waiting);
    let other_owner = handle.clone();
    let (joining, second_entered) = mpsc::sync_channel(1);
    handle
        .quit_drain_hooks
        .lock()
        .expect("join observer")
        .retirement_join = Some(joining);
    let router = super::super::super::PrimaryRouter {
        handle,
        primary_writer_worker: Some(worker),
        fs_worker: None,
    };
    let shutdown = std::thread::spawn(move || router.shutdown());
    let observed = joined.recv_timeout(Duration::from_secs(2));
    let other = std::thread::spawn(move || other_owner.join_direct_retirement());
    let concurrent = second_entered.recv_timeout(Duration::from_secs(2));
    let before_release = other.is_finished();
    let charged = count(&writer);
    resume.send(()).expect("release terminal");
    let wire = keld_ipc::link::read_frame(&mut peer);
    shutdown
        .join()
        .expect("router joins")
        .expect("retirement and physical writer succeeded");
    other
        .join()
        .expect("other owner joined")
        .expect("original outcome already collected");
    observed.expect("terminal router joined the held receipt");
    concurrent.expect("other owner waited for the same closing source");
    assert!(!before_release);
    assert_eq!(charged, 1);
    let (header, bytes) = wire.expect("original peer read the terminal");
    assert_eq!(
        (header.kind, header.channel, header.corr),
        (FrameKind::Err, keld_ipc::LIFECYCLE_CHANNEL, quit)
    );
    assert_eq!(
        keld_ipc::codec::decode::<keld_ipc::CallError>(&bytes).expect("terminal error"),
        keld_ipc::CallError::generation_retired()
    );
    assert_eq!(count(&writer), 0);
}

#[test]
fn direct_owner_answers_while_bound_waits_for_original_write_completion()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::app_session::tests::accepted_primary_identity_linux::{AcceptedRole, read_control};
    use crate::app_session::{DirectPrimaryOwner, PrimaryRouter, SessionShutdownState};
    use keld_runtime::primary::{PrimaryRoleConfig, PrimaryRoleSupervisor};
    use std::io::Write as _;

    let _custody = keld_runtime::windows_job::install_host_death_job()?;
    let (listener, config) = AcceptedRole::controlled_config(PrimaryRoleConfig::primary("bun"));
    let (supervisor, recovery) = PrimaryRoleSupervisor::start_with_bound_generations_gated(config)?;
    let (bound, mut first) = AcceptedRole::bind_control(&supervisor, &listener);
    let shutdown = SessionShutdownState::new();
    let (ui, _events) = mpsc::channel();
    let mut owner = DirectPrimaryOwner::start(supervisor, recovery, ui.clone(), shutdown.clone())?;
    let router =
        PrimaryRouter::start_bound(bound, ui, owner.handle(), shutdown, None, Some(true), None)?;
    let handle = router.handle();
    owner.attach_router(handle.clone())?;
    handle.signal_ready()?;

    let (returned, physical) = mpsc::sync_channel(1);
    let (resume, publish) = mpsc::sync_channel(1);
    let (held, held_bound) = mpsc::sync_channel(1);
    handle
        .quit_drain_hooks
        .lock()
        .expect("bound fixture")
        .retirement_bound = Some(held);
    handle
        .primary_writer_owner()?
        .shared
        .state
        .lock()
        .expect("physical writer")
        .before_completion = Some(worker::CompletionHook { returned, publish });

    writeln!(first.get_mut(), "ECHO")?;
    assert_eq!(
        physical.recv_timeout(Duration::from_secs(5))?.0,
        WriteCompletion::Written
    );
    assert_eq!(read_control(&mut first), "ECHO-OK");
    owner.handle().fail_generation(1)?;
    let mut successor = AcceptedRole::accept_control(&listener);
    assert_eq!(read_control(&mut successor), "BOUND");
    let observed = held_bound.recv_timeout(Duration::from_secs(5));
    let answered = owner.handle().fail_generation(1);
    let installed_early = handle.is_current(2);
    resume.send(())?;
    assert_eq!(observed?, 2);
    answered?;
    assert!(!installed_early);
    writeln!(successor.get_mut(), "ECHO")?;
    assert_eq!(read_control(&mut successor), "ECHO-OK");
    assert!(handle.is_current(2));
    router.shutdown()?;
    owner.shutdown()?;
    Ok(())
}

#[test]
fn direct_admission_error_surfaces_before_the_previous_write_quiesces() {
    let (mut handle, mut peer, _commands, _windows) = initial_ready_router_with_window_loop();
    let link = target(&handle);
    let (writer, mut worker) = PrimaryWriterWorker::start(handle.clone()).expect("writer");
    handle.primary_writer = Some(writer.clone());
    {
        let mut current = handle.current.lock().expect("current");
        let active = current.as_mut().expect("original");
        active.writer_link = Some(Arc::clone(&link));
        active.pending_quit = Some(CorrelationId(68));
    }
    let (held, resume) = writer.hold_next_dequeue_for_test();
    let receipt = send(frame(&writer, &link, &[68]));
    held.recv_timeout(Duration::from_secs(3))
        .expect("original write dequeued");
    writer.fail_next_send_for_test(WriterRefusal::Disconnected);
    let (send_result, result) = mpsc::sync_channel(1);
    let owner = handle.clone();
    let retirement = std::thread::spawn(move || send_result.send(owner.start_direct_retirement(1)));
    let before_release = result.recv_timeout(Duration::from_secs(2));
    let pending = handle
        .service_direct_retirement()
        .expect("service before release");
    resume.send(()).expect("release original write");
    assert_eq!(
        keld_ipc::link::read_frame(&mut peer)
            .expect("already admitted frame")
            .1,
        [68]
    );
    retirement
        .join()
        .expect("owner returned")
        .expect("observer present");
    before_release
        .expect("admission failure preceded release")
        .expect_err("terminal admission failed");
    assert!(pending.is_pending());
    handle
        .join_direct_retirement()
        .expect("close original after completion");
    assert_eq!(
        receipt.poll().expect("original receipt"),
        Some(WriteCompletion::Written)
    );
    drop(receipt);
    worker.stop_and_join().expect("writer joined");
}

#[test]
fn bound_link_retains_its_written_receipt_through_normal_worker_exit() {
    let (router, _unused, _commands, _windows) = initial_ready_router_with_window_loop();
    let caller = target(&router).caller().clone();
    let (stream, mut peer) = crate::app_session::tests::primary_test_stream_pair();
    let (writer, mut worker) = PrimaryWriterWorker::start(router).expect("writer");
    let link = writer
        .bind_link(stream, caller)
        .expect("original bound writer link");
    let (held, resume) = writer.hold_next_dequeue_for_test();
    let receipt = send(frame(&writer, &link, &[5, 8]));
    held.recv_timeout(Duration::from_secs(3))
        .expect("original packet in progress");
    let (snapshot, owner) = link.retirement_writes(Some(&writer));
    owner.expect("original writer owns the census");
    assert!(snapshot.arm());
    resume.send(()).expect("publish the frame");
    assert_eq!(
        keld_ipc::link::read_frame(&mut peer)
            .expect("actual frame")
            .1,
        [5, 8]
    );
    assert_eq!(
        receipt.wait(deadline()).expect("write completed"),
        WriteCompletion::Written
    );
    assert!(!snapshot.arm());
    let end = RetirementWrites::Worker(writer.clone());
    assert!(end.arm(), "a live idle writer has not ended");
    worker.stop_and_join().expect("ordinary shutdown");
    end.wait_for_worker();
    assert!(!end.arm());
    assert_eq!(
        count(&writer),
        1,
        "worker exit cannot release source custody"
    );
    assert_eq!(
        receipt.poll().expect("actual original result"),
        Some(WriteCompletion::Written)
    );
    drop(receipt);
    assert_eq!(count(&writer), 0);
}
