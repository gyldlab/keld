#!/usr/bin/env bash
# One observable merge-admission decision over the jobs in ci.yml.
set -euo pipefail

fail() {
    echo "CI-REQUIRED: $1" >&2
    return 1
}

require_success() {
    local label="$1"
    local result="$2"
    if [[ "$result" != "success" ]]; then
        fail "$label must succeed, got '$result'. Re-run the exact head after the CI service is healthy; do not treat missing, skipped, cancelled, or failed evidence as a pass."
    fi
}

require_routed_result() {
    local label="$1"
    local result="$2"
    local selected="$3"
    case "$selected" in
        true)
            require_success "$label" "$result"
            ;;
        false)
            if [[ "$result" != "skipped" ]]; then
                fail "$label must report skipped when the router marks it inapplicable, got '$result'. Keep the job condition and router output aligned."
            fi
            ;;
        *)
            fail "$label received invalid router applicability '$selected'. The router must emit exactly 'true' or 'false'."
            ;;
    esac
}

# The MSRV and doctest handoff is the actual native matrix result. The
# workflow validators freeze each embedded command and route independently.
require_embedded_rust_result() {
    local label="$1" result="$2" selected="$3" aggregate="$4" rust="$5"
    if [[ "$result" != "$aggregate" ]]; then
        fail "$label result must agree with the native matrix result."
        return 1
    fi
    case "$selected" in
        true)
            if [[ "$rust" != true ]]; then
                fail "$label was selected without Rust."
                return 1
            fi
            require_success "$label (native matrix)" "$result"
            ;;
        false) ;;
        *)
            fail "$label received invalid router applicability '$selected'."
            return 1
            ;;
    esac
}

# Argument layout (36): 1 change router; 2-10 core job results; 11-18 lane
# router outputs; 19-21 CodeQL rust, javascript-typescript and actions job
# results; 22-24 their router outputs; 25 dependency review; 26 workspace
# contracts job result; 27 its router output; 28 the triggering event name;
# 29 the router's rust_documentation_only output; 30 its check_os output;
# 31 native matrix result for embedded doctests; 32 its router output; 33 Windows media acceptance
# job result; 34 its router output; 35 independent router contract test result;
# 36 rustfmt applicability.
readonly CHECK_ARGUMENT_COUNT=36
check_results() {
    if [[ "$#" -ne "$CHECK_ARGUMENT_COUNT" ]]; then
        fail "expected 10 routed/core job results, 8 router outputs, 3 CodeQL job results, 3 CodeQL router outputs, 1 dependency review result, workspace contracts, event and OS routes, doctests, Windows media, independent router contract test result and rustfmt route, got $#; restore the required job's complete needs and applicability handoff."
        return
    fi

    require_success "change router" "$1" || return 1
    require_success "gitleaks" "$8" || return 1
    # This independent job is unconditionally required even if no Rust/TS/docs
    # sources changed. Its tests must not delay the router's output emission.
    require_success "independent router contract tests" "${35}" || return 1
    if [[ "${36}" != "${11}" && ( "${36}" != false || "${29}" != true ) ]]; then
        fail "Only a documentation-only Rust selection may omit rustfmt."
        return 1
    fi
    # Full Rust matrices run rustfmt on the Ubuntu check runner. A
    # documentation-only matrix has no Ubuntu leg and retains the fallback.
    if [[ "${36}:${29}" == true:false ]]; then
        require_routed_result "standalone rustfmt" "$2" false || return 1
    else
        require_routed_result "rustfmt" "$2" "${36}" || return 1
    fi
    require_routed_result "cross-platform clippy + test" "$3" "${11}" || return 1
    require_routed_result "Bun TypeScript tests" "$4" "${12}" || return 1
    require_routed_result "Linux GUI smoke" "$5" "${13}" || return 1
    require_embedded_rust_result "MSRV" "$6" "${14}" "$3" "${11}" || return 1
    if [[ "${14}" == true && "${29}" != false ]]; then
        fail "MSRV requires the full native check matrix, including Ubuntu and macOS."
        return 1
    fi
    require_routed_result "cargo-deny" "$7" "${15}" || return 1
    case "${16}:${17}" in
        true:true | true:false | false:true)
            require_routed_result "documentation and repository hygiene" "$9" true || return 1
            ;;
        false:false)
            require_routed_result "documentation and repository hygiene" "$9" false || return 1
            ;;
        *)
            fail "documentation and repository hygiene received invalid router applicability '${16}:${17}'. Both router outputs must be exactly 'true' or 'false'."
            return 1
            ;;
    esac
    require_routed_result "Mermaid diagram validation/render" "${10}" "${18}" || return 1
    # Pull requests route each language on its own inputs; push and every
    # unknown/all input select all three, which the router owns (#624).
    require_routed_result "CodeQL rust analysis and upload" "${19}" "${22}" || return 1
    require_routed_result "CodeQL javascript-typescript analysis and upload" "${20}" "${23}" || return 1
    require_routed_result "CodeQL actions analysis and upload" "${21}" "${24}" || return 1
    require_success "dependency review" "${25}" || return 1
    require_routed_result "Windows workspace path and process contracts" "${26}" "${27}" || return 1
    if [[ "${27}" == true ]]; then
        require_success "Ubuntu workspace contracts in hygiene" "$9" || return 1
    fi
    require_push_codeql "${28}" "${22}" "${23}" "${24}" || return 1
    require_check_os "${11}" "${29}" "${30}" || return 1
    # Doctests are a Rust lane (#632): selected only within a Rust selection.
    if [[ "${32}" == true && "${11}" != true ]]; then
        fail "doctests were selected without a Rust selection; the router selects them only for Rust packages with a library target."
        return 1
    fi
    require_embedded_rust_result "doctests" "${31}" "${32}" "$3" "${11}" || return 1
    # The independent WebView2 media acceptance job is selected for Rust
    # changes that include keld-wv. Its success is required in addition to
    # the Windows Clippy/test matrix; a selected skip cannot become green.
    if [[ "${34}" == true && "${11}" != true ]]; then
        fail "Windows media acceptance was selected without a Rust selection; the media route requires Rust and keld-wv."
        return 1
    fi
    require_routed_result "Windows WebView2 media acceptance" "${33}" "${34}" || return 1
}

# A push to main must analyse every CodeQL language; this does not trust the
# router to have said so (#624). Only the workflow's own triggers are admitted.
require_push_codeql() {
    local event="$1"
    shift
    case "$event" in
        push)
            local route
            for route in "$@"; do
                if [[ "$route" != true ]]; then
                    fail "a push must select every CodeQL language, got routes '$*'. Restore the router's push selection; main needs a complete baseline."
                    return 1
                fi
            done
            ;;
        pull_request) ;;
        *)
            fail "unsupported event '$event' for the required result. The workflow runs on push and pull_request only; review this evaluator before adding a trigger."
            return 1
            ;;
    esac
}

# The check job's OS list must be one of the router's two canonical values
# and agree with why Rust was selected: Windows alone for a selection reached
# only through documentation reads, all three OSes otherwise (#624).
readonly ALL_CHECK_OS='["ubuntu-latest","macos-latest","windows-latest"]'
readonly DOCUMENTATION_CHECK_OS='["windows-latest"]'
require_check_os() {
    local rust="$1"
    local documentation_only="$2"
    local check_os="$3"
    case "$rust:$documentation_only" in
        true:true)
            if [[ "$check_os" != "$DOCUMENTATION_CHECK_OS" ]]; then
                fail "a documentation-only Rust selection must run check on exactly $DOCUMENTATION_CHECK_OS, got '$check_os'."
                return 1
            fi
            ;;
        true:false | false:false)
            if [[ "$check_os" != "$ALL_CHECK_OS" ]]; then
                fail "a code or build Rust selection must run check on exactly $ALL_CHECK_OS, got '$check_os'."
                return 1
            fi
            ;;
        *)
            fail "invalid rust/rust_documentation_only applicability '$rust:$documentation_only'. A documentation-only selection must also select Rust, and both outputs must be exactly 'true' or 'false'."
            return 1
            ;;
    esac
}

# Derive the new lanes from the existing, independently validated routing
# values. A routed matrix succeeds only when every member succeeds.
check_macos_results() {
    if [[ "$#" -ne 10 ]]; then
        fail "expected Rust route, OS route, package list, GUI matrix result, macOS tooling result, three inventory digests, workspace and doctest routes, got $#."
        return 1
    fi
    local mac=false gui=false tooling=false
    case "$9:${10}" in
        true:true | true:false | false:true | false:false) ;;
        *)
            fail "invalid native macOS workspace/doctest applicability '$9:${10}'."
            return 1
            ;;
    esac
    if [[ "${10}" == true && "$1" != true ]]; then
        fail "native macOS doctests require a Rust selection."
        return 1
    fi
    case "$1:$2" in
        "true:$ALL_CHECK_OS") mac=true ;;
        "true:$DOCUMENTATION_CHECK_OS" | "false:$ALL_CHECK_OS") ;;
        *)
            fail "invalid macOS routed OS selection '$1:$2'."
            return 1
            ;;
    esac
    if [[ "$mac" == true ]]; then
        if [[ -z "${3// /}" ]]; then
            fail "macOS Rust selection must include a nonempty routed package list."
            return 1
        fi
        if [[ " $3 " == *" keld-host "* ]]; then gui=true; fi
    fi
    require_routed_result "macOS native GUI shards" "$4" "$gui" || return 1
    # The native check matrix owns macOS doctests when it selects macOS.
    if [[ "$9" == true || ( "${10}" == true && "$mac" != true ) ]]; then
        tooling=true
    fi
    require_routed_result "macOS native tooling contracts" "$5" "$tooling" || return 1
    if [[ "$gui" == true ]]; then
        local digest
        for digest in "$6" "$7" "$8"; do
            if [[ ! "$digest" =~ ^[0123456789abcdef]{64}$ ]]; then
                fail "macOS GUI shard inventory digest is missing or invalid. Re-run the exact head with all three shards."
                return 1
            fi
        done
        if [[ "$6" != "$7" || "$6" != "$8" ]]; then
            fail "macOS GUI shard inventory digests disagree; the runners did not verify the same partition."
            return 1
        fi
        echo "MACOS_SHARD_PARITY: all three inventory digests agree ($6)"
    fi
}

macos_shard_self_test() {
    local digest=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
    local other=bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
    check_macos_results true "$ALL_CHECK_OS" "keld-cli keld-host" success success "$digest" "$digest" "$digest" true true >/dev/null || return 1
    check_macos_results true "$ALL_CHECK_OS" "keld-cli keld-host" success skipped "$digest" "$digest" "$digest" false true >/dev/null || return 1
    check_macos_results true "$ALL_CHECK_OS" "keld-host-extra keld-cli" skipped skipped "" "" "" false false || return 1
    check_macos_results true "$DOCUMENTATION_CHECK_OS" keld-host skipped skipped "" "" "" false false || return 1
    check_macos_results false "$ALL_CHECK_OS" "" skipped skipped "" "" "" false false || return 1
    local result
    for result in skipped cancelled failure missing ''; do
        if check_macos_results true "$ALL_CHECK_OS" keld-host "$result" skipped "$digest" "$digest" "$digest" false false >/dev/null 2>&1 ||
            check_macos_results true "$ALL_CHECK_OS" keld-host success "$result" "$digest" "$digest" "$digest" true false >/dev/null 2>&1; then
            fail "selected macOS lane accepted '$result'."
            return 1
        fi
    done
    local index invalid
    local -a digests
    for index in 0 1 2; do
        for invalid in "$other" "" "${digest%a}" "${digest}g"; do
            digests=("$digest" "$digest" "$digest")
            digests[index]="$invalid"
            if check_macos_results true "$ALL_CHECK_OS" keld-host success skipped "${digests[@]}" false false >/dev/null 2>&1; then
                fail "macOS GUI inventory accepted an invalid or inconsistent digest from shard $((index + 1))."
                return 1
            fi
        done
    done
    if check_macos_results true "$ALL_CHECK_OS" keld-host success skipped "${digest%a}" "${digest%a}" "${digest%a}" false false >/dev/null 2>&1 ||
        check_macos_results true "$ALL_CHECK_OS" keld-host-extra success skipped "" "" "" false false >/dev/null 2>&1 ||
        check_macos_results true "$DOCUMENTATION_CHECK_OS" keld-host skipped success "" "" "" false false >/dev/null 2>&1 ||
        check_macos_results true "$ALL_CHECK_OS" "" skipped skipped "" "" "" false false >/dev/null 2>&1 ||
        check_macos_results true '[]' keld-host skipped skipped "" "" "" false false >/dev/null 2>&1 ||
        check_macos_results true "$ALL_CHECK_OS" keld-host success success "$digest" "$digest" "$digest" false true >/dev/null 2>&1 ||
        check_macos_results true "$ALL_CHECK_OS" keld-host success skipped "$digest" "$digest" false false >/dev/null 2>&1; then
        fail "invalid macOS route, missing result, or matching malformed inventories were accepted."
        return 1
    fi
    check_macos_results false "$ALL_CHECK_OS" "" skipped success "" "" "" true false >/dev/null || return 1
    check_macos_results true "$DOCUMENTATION_CHECK_OS" keld-ipc skipped success "" "" "" false true >/dev/null || return 1
    for result in skipped cancelled failure missing ''; do
        if check_macos_results false "$ALL_CHECK_OS" "" skipped "$result" "" "" "" true false >/dev/null 2>&1 ||
            check_macos_results true "$DOCUMENTATION_CHECK_OS" keld-ipc skipped "$result" "" "" "" false true >/dev/null 2>&1; then
            fail "selected native macOS workspace or doctests accepted '$result'."
            return 1
        fi
    done
    if check_macos_results false "$ALL_CHECK_OS" "" skipped success "" "" "" false false >/dev/null 2>&1 ||
        check_macos_results false "$ALL_CHECK_OS" "" skipped success "" "" "" false true >/dev/null 2>&1 ||
        check_macos_results false "$ALL_CHECK_OS" "" skipped success "" "" "" missing false >/dev/null 2>&1; then
        fail "unselected or invalid macOS tooling routes were admitted."
        return 1
    fi
    echo "ok: macOS requires routed native tooling success and matching GUI shard inventories"
}

# Older self-test rows predate Mermaid (18 arguments) and per-language CodeQL
# routing (20 arguments, one always-selected CodeQL result). Widen them with
# the meaning they had then; check_results accepts only the current 36.
normalize_self_test_args() {
    local original_count="$#"
    local -a args=("$@")
    if [[ "${#args[@]}" -eq 18 ]]; then
        args=("${args[@]:0:9}" skipped "${args[@]:9:7}" false "${args[@]:16:2}")
    fi
    if [[ "${#args[@]}" -eq 20 ]]; then
        args=("${args[@]:0:18}" "${args[18]}" "${args[18]}" "${args[18]}" true true true "${args[19]}")
    fi
    # Rows before the workspace contracts job had no such job: it is skipped.
    if [[ "${#args[@]}" -eq 25 ]]; then
        args=("${args[@]}" skipped false)
    fi
    # Rows before the event and check OS handoff were pull requests whose Rust
    # selection, if any, ran on every OS.
    if [[ "${#args[@]}" -eq 27 ]]; then
        args=("${args[@]}" pull_request false "$ALL_CHECK_OS")
    fi
    # Older rows did not have a doctest handoff; it now aliases the native matrix.
    if [[ "${#args[@]}" -eq 30 ]]; then
        args=("${args[@]}" "${args[2]}" false)
    fi
    # Rows before the standalone Windows media lane had no such job.
    if [[ "${#args[@]}" -eq 32 ]]; then
        args=("${args[@]}" skipped false)
    fi
    # Historical self-tests ran the router's contract suite in its own job.
    # Only test fixtures can supply this synthetic success: the real `check`
    # rejects 34 arguments and demands the separate result from GitHub.
    if [[ "${#args[@]}" -eq 34 ]]; then
        args=("${args[@]}" success)
    fi
    # Historical fixtures tied rustfmt to the Rust job.
    if [[ "${#args[@]}" -eq 35 ]]; then
        args=("${args[@]}" "${args[10]}")
    fi
    # Historical rows assumed the full Rust matrix used a separate formatter.
    if [[ "$original_count" -lt 36 && "${args[10]}" == true &&
          "${args[28]}" == false && "${args[1]}" == success ]]; then
        args[1]=skipped
    fi
    normalized_args=("${args[@]}")
}

expect_pass() {
    local label="$1"
    shift
    local -a normalized_args=()
    normalize_self_test_args "$@"
    if ! check_results "${normalized_args[@]}" >/dev/null 2>&1; then
        fail "self-test '$label' unexpectedly failed"
    fi
}

expect_fail() {
    local label="$1"
    shift
    local -a normalized_args=()
    normalize_self_test_args "$@"
    if check_results "${normalized_args[@]}" >/dev/null 2>&1; then
        fail "self-test '$label' unexpectedly passed"
    fi
}

# Docs-only pull request: every lane and every CodeQL language is inapplicable.
docs_only_prefix=(success skipped skipped skipped skipped skipped skipped success skipped skipped
    false false false false false false false false)

codeql_self_test() {
    expect_pass "docs-only pull request skips every CodeQL language" \
        "${docs_only_prefix[@]}" skipped skipped skipped false false false success
    expect_pass "every selected CodeQL language succeeds" \
        "${docs_only_prefix[@]}" success success success true true true success
    local index result
    local -a results routes
    for index in 0 1 2; do
        results=(skipped skipped skipped)
        routes=(false false false)
        results[index]=success
        routes[index]=true
        expect_pass "only selected CodeQL language $index runs" \
            "${docs_only_prefix[@]}" "${results[@]}" "${routes[@]}" success
        # Negative control for the row above: the same selection, skipped.
        results[index]=skipped
        expect_fail "selected CodeQL language $index cannot be skipped" \
            "${docs_only_prefix[@]}" "${results[@]}" "${routes[@]}" success
        for result in failure cancelled missing ''; do
            results[index]="$result"
            expect_fail "selected CodeQL language $index '$result' is not analysis evidence" \
                "${docs_only_prefix[@]}" "${results[@]}" "${routes[@]}" success
        done
        results=(skipped skipped skipped)
        routes=(false false false)
        for result in success failure cancelled; do
            results[index]="$result"
            expect_fail "unselected CodeQL language $index '$result' must be skipped" \
                "${docs_only_prefix[@]}" "${results[@]}" "${routes[@]}" success
        done
        results=(skipped skipped skipped)
        for result in missing '' TRUE; do
            routes=(false false false)
            routes[index]="$result"
            expect_fail "invalid CodeQL applicability '$result' for language $index is not evidence" \
                "${docs_only_prefix[@]}" "${results[@]}" "${routes[@]}" success
        done
    done
    if check_results "${docs_only_prefix[@]}" skipped skipped skipped false false false skipped false \
        pull_request false "$ALL_CHECK_OS" >/dev/null 2>&1; then
        fail "missing dependency review handoff was accepted"
    fi
    if check_results "${docs_only_prefix[@]}" skipped skipped skipped false false success skipped false \
        pull_request false "$ALL_CHECK_OS" >/dev/null 2>&1; then
        fail "missing CodeQL route handoff was accepted"
    fi
    if check_results "${docs_only_prefix[@]}" success success >/dev/null 2>&1; then
        fail "the pre-#624 single CodeQL handoff was accepted"
    fi
    echo "ok: CodeQL applicability is checked per language"
}

workspace_self_test() {
    local -a prefix=("${docs_only_prefix[@]}" skipped skipped skipped false false false success)
    expect_pass "unselected workspace contracts skip" "${prefix[@]}" skipped false
    expect_fail "workspace selection cannot omit Ubuntu hygiene" "${prefix[@]}" success true
    prefix[15]=true  # Select the hygiene job for the Ubuntu workspace suite.
    local result
    for result in skipped failure cancelled missing ''; do
        prefix[8]="$result"
        expect_fail "Ubuntu workspace contracts require hygiene success, got '$result'" "${prefix[@]}" success true
    done
    prefix[8]=success
    expect_pass "selected workspace contracts succeed" "${prefix[@]}" success true
    # The dedicated Windows job must also agree with its route.
    expect_fail "selected workspace contracts cannot be skipped" "${prefix[@]}" skipped true
    expect_fail "unselected workspace contracts must not run" "${prefix[@]}" success false
    for result in failure cancelled missing ''; do
        expect_fail "selected workspace contracts '$result' is not evidence" "${prefix[@]}" "$result" true
    done
    expect_fail "invalid workspace applicability is not evidence" "${prefix[@]}" skipped missing
    if check_results "${prefix[@]}" skipped pull_request false "$ALL_CHECK_OS" >/dev/null 2>&1; then
        fail "missing workspace route handoff was accepted"
    fi
    echo "ok: workspace contracts applicability is checked"
}

push_and_check_os_self_test() {
    local -a codeql_all=(success success success true true true success skipped false)
    expect_pass "push with every CodeQL language selected" \
        "${docs_only_prefix[@]}" "${codeql_all[@]}" push false "$ALL_CHECK_OS"
    local index
    local -a results routes
    for index in 0 1 2; do
        results=(success success success)
        routes=(true true true)
        results[index]=skipped
        routes[index]=false
        # The same row passes as a pull request, so only the push rule rejects it.
        expect_pass "pull request may skip CodeQL language $index" \
            "${docs_only_prefix[@]}" "${results[@]}" "${routes[@]}" success skipped false \
            pull_request false "$ALL_CHECK_OS"
        expect_fail "push cannot skip CodeQL language $index" \
            "${docs_only_prefix[@]}" "${results[@]}" "${routes[@]}" success skipped false \
            push false "$ALL_CHECK_OS"
    done
    local event
    for event in workflow_dispatch '' PUSH; do
        expect_fail "event '$event' is not an admitted trigger" \
            "${docs_only_prefix[@]}" "${codeql_all[@]}" "$event" false "$ALL_CHECK_OS"
    done

    # Rust selected (fmt and check succeed); vary only the check OS handoff.
    local -a rust_prefix=(success success success skipped skipped success skipped success skipped skipped
        true false false false false false false false
        skipped skipped skipped false false false success skipped false pull_request)
    expect_pass "documentation-only Rust runs on Windows alone" "${rust_prefix[@]}" true "$DOCUMENTATION_CHECK_OS"
    expect_pass "code Rust selection runs on every OS" "${rust_prefix[@]}" false "$ALL_CHECK_OS"
    # Negative controls: the two valid values swapped, and every other shape.
    expect_fail "documentation-only Rust cannot run on every OS" "${rust_prefix[@]}" true "$ALL_CHECK_OS"
    expect_fail "code Rust selection cannot run on Windows alone" "${rust_prefix[@]}" false "$DOCUMENTATION_CHECK_OS"
    local check_os
    for check_os in '' '[]' '["ubuntu-latest"]' '["macos-latest"]' \
        '["windows-latest","macos-latest","ubuntu-latest"]' '["ubuntu-latest","macos-latest"]' \
        '[ "windows-latest" ]' '["windows-latest","linux"]' 'windows-latest'; do
        expect_fail "check_os '$check_os' is not a router value for documentation-only Rust" \
            "${rust_prefix[@]}" true "$check_os"
        expect_fail "check_os '$check_os' is not a router value for code Rust" \
            "${rust_prefix[@]}" false "$check_os"
    done
    expect_fail "documentation-only without a Rust selection is not evidence" \
        "${docs_only_prefix[@]}" skipped skipped skipped false false false success skipped false \
        pull_request true "$DOCUMENTATION_CHECK_OS"
    expect_fail "invalid documentation-only applicability is not evidence" \
        "${rust_prefix[@]}" missing "$ALL_CHECK_OS"
    echo "ok: push CodeQL selection and check OS list are checked"
}

doctest_self_test() {
    # Rust selected (fmt and check succeed) with every other lane skipped.
    local -a rust_row=(success success success skipped skipped success skipped success skipped skipped
        true false false false false false false false
        skipped skipped skipped false false false success skipped false pull_request false "$ALL_CHECK_OS")
    expect_pass "selected doctests succeed" "${rust_row[@]}" success true
    expect_pass "a Rust selection without a library package skips only the doctest step" "${rust_row[@]}" success false
    # Negative controls for the two rows above.
    expect_fail "selected doctests cannot be skipped" "${rust_row[@]}" skipped true
    expect_fail "unselected doctest handoff must match actual matrix" "${rust_row[@]}" skipped false
    local result
    for result in failure cancelled missing ''; do
        expect_fail "selected doctests '$result' are not evidence" "${rust_row[@]}" "$result" true
    done
    expect_fail "invalid doctest applicability is not evidence" "${rust_row[@]}" success missing
    # Doctests are a Rust lane: they cannot be selected without Rust.
    expect_fail "doctests selected without Rust are not evidence" \
        "${docs_only_prefix[@]}" skipped skipped skipped false false false success skipped false \
        pull_request false "$ALL_CHECK_OS" success true
    if check_results "${rust_row[@]}" success >/dev/null 2>&1; then
        fail "missing doctest route handoff was accepted"
    fi
    local -a selected_msrv=("${rust_row[@]}" success true skipped false success)
    selected_msrv[13]=true
    expect_pass "embedded MSRV and doctests succeed on the full matrix" "${selected_msrv[@]}"
    selected_msrv[5]=skipped
    expect_fail "selected MSRV cannot use a skipped alias" "${selected_msrv[@]}"
    selected_msrv[5]=success
    selected_msrv[28]=true
    selected_msrv[29]="$DOCUMENTATION_CHECK_OS"
    expect_fail "selected MSRV cannot lose its Ubuntu/macOS matrix" "${selected_msrv[@]}"
    echo "ok: embedded MSRV and doctest applicability is checked"
}

windows_media_self_test() {
    # Rust selected, with formatting and all three native check legs present.
    # The media gate is independently routed when keld-wv is selected.
    local -a rust_row=(success success success skipped skipped success skipped success skipped skipped
        true false false false false false false false
        skipped skipped skipped false false false success skipped false
        pull_request false "$ALL_CHECK_OS" success false)
    expect_pass "selected Windows media acceptance succeeds" "${rust_row[@]}" success true
    expect_pass "unselected Windows media acceptance skips" "${rust_row[@]}" skipped false

    local result
    for result in skipped cancelled failure missing ''; do
        expect_fail "selected Windows media '$result' is not acceptance evidence" \
            "${rust_row[@]}" "$result" true
    done
    for result in success cancelled failure missing ''; do
        expect_fail "unselected Windows media '$result' must be skipped" \
            "${rust_row[@]}" "$result" false
    done
    local route
    for route in missing '' TRUE; do
        expect_fail "invalid Windows media applicability '$route' is not evidence" \
            "${rust_row[@]}" skipped "$route"
    done

    # The selected media job requires Rust; a rogue selected result cannot
    # make a non-Rust routing decision look green.
    local -a non_rust_row=("${docs_only_prefix[@]}" skipped skipped skipped false false false
        success skipped false pull_request false "$ALL_CHECK_OS" skipped false)
    expect_fail "Windows media cannot be selected without Rust" \
        "${non_rust_row[@]}" success true

    # Actual hosted invocations must supply both the result and applicability,
    # even if the self-tests normalize historical shorter fixtures.
    if check_results "${rust_row[@]}" success >/dev/null 2>&1; then
        fail "missing Windows media route handoff was accepted"
    fi
    if check_results "${rust_row[@]}" >/dev/null 2>&1; then
        fail "legacy 32-argument hosted handoff was accepted"
    fi
    echo "ok: Windows media acceptance is independently required when routed"
}

rustfmt_self_test() {
    local -a row=(success skipped success skipped skipped success skipped success success skipped
        true false false false false false true false
        skipped skipped skipped false false false success skipped false pull_request
        true "$DOCUMENTATION_CHECK_OS" success true skipped false success)
    expect_pass "reader-only Rust can omit formatting" "${row[@]}" false
    expect_fail "mixed reader change cannot skip formatting" "${row[@]}" true
    local route result
    for route in missing '' TRUE; do
        expect_fail "invalid rustfmt route '$route'" "${row[@]}" "$route"
    done
    if check_results "${row[@]}" >/dev/null 2>&1; then
        fail "missing rustfmt applicability was accepted"
        return 1
    fi
    for result in failure cancelled missing ''; do
        row[1]="$result"
        expect_fail "rustfmt '$result' cannot satisfy a required job" "${row[@]}" true
        expect_fail "rustfmt '$result' cannot replace an explicit skip" "${row[@]}" false
    done
    row[1]=success
    expect_pass "mixed reader change checks formatting" "${row[@]}" true
    expect_fail "inapplicable formatting must skip" "${row[@]}" false
    row[1]=skipped
    row[28]=false
    row[29]="$ALL_CHECK_OS"
    expect_fail "Rust source cannot drop formatting" "${row[@]}" false
    expect_pass "full Rust matrix embeds formatting and skips standalone runner" "${row[@]}" true
    for result in failure cancelled missing ''; do
        row[2]="$result"
        expect_fail "embedded rustfmt rejects native matrix '$result'" "${row[@]}" true
    done
    row[2]=success
    row[1]=success
    expect_fail "full Rust matrix must not allocate standalone rustfmt" "${row[@]}" true
}

router_contract_self_test() {
    # Even a docs-only run must execute the independent router contract suite.
    local -a row=("${docs_only_prefix[@]}" skipped skipped skipped false false false success
        skipped false pull_request false "$ALL_CHECK_OS" skipped false skipped false)
    expect_pass "independent router contract tests succeed" "${row[@]}" success
    local outcome
    for outcome in skipped cancelled failure missing ''; do
        expect_fail "independent router contracts '$outcome' are not admissible" \
            "${row[@]}" "$outcome"
    done
    local -a normalized_args=()
    local diagnostic
    row[7]=failure
    normalize_self_test_args "${row[@]}" failure
    if diagnostic="$(check_results "${normalized_args[@]}" 2>&1)" || [[ "$diagnostic" != *gitleaks* ]]; then
        fail "a failed scan must be identified even when its shared router job also fails"
    fi
    row[7]=success
    if check_results "${row[@]}" >/dev/null 2>&1; then
        fail "the 34-argument hosted handoff omitting independent router contracts was accepted"
        return 1
    fi
    echo "ok: independent router contract tests cannot disappear or false-green"
}

self_test() {
    expect_pass "all applicable jobs succeed" \
        success success success success success success success success success \
        true true true true true true true success success
    expect_pass "router-proven inapplicable jobs skip" \
        success skipped skipped skipped skipped skipped skipped success skipped \
        false false false false false false false success success

    expect_pass "selected Mermaid validation and rendering succeeds" \
        success success success success success success success success success success \
        true true true true true true true true success success
    expect_fail "selected Mermaid rendering cannot be skipped" \
        success skipped skipped skipped skipped skipped skipped success skipped skipped \
        false false false false false false false true success success
    expect_fail "unselected Mermaid job must be skipped" \
        success skipped skipped skipped skipped skipped skipped success skipped success \
        false false false false false false false false success success
    expect_fail "invalid Mermaid applicability is not evidence" \
        success skipped skipped skipped skipped skipped skipped success skipped skipped \
        false false false false false false false missing success success

    expect_fail "missing gitleaks is not green" \
        success skipped skipped skipped skipped skipped skipped skipped skipped \
        false false false false false false false success success
    expect_fail "cancelled gitleaks is not green" \
        success skipped skipped skipped skipped skipped skipped cancelled skipped \
        false false false false false false false success success
    expect_fail "failed selected test is not green" \
        success success failure skipped skipped success skipped success success \
        true false false true false true false success success
    expect_fail "selected job cannot disappear as skipped" \
        success skipped skipped skipped skipped skipped skipped success skipped \
        true false false false false false false success success
    expect_fail "unselected job cannot silently run" \
        success success skipped skipped skipped skipped skipped success skipped \
        false false false false false false false success success
    expect_fail "invalid router output is not evidence" \
        success skipped skipped skipped skipped skipped skipped success skipped \
        missing false false false false false false success success
    expect_fail "cancelled router cannot skip everything green" \
        cancelled skipped skipped skipped skipped skipped skipped success skipped \
        false false false false false false false success success
    expect_fail "missing result handoff is rejected" \
        success skipped skipped skipped skipped skipped skipped success skipped \
        false false false false false false success success
    if check_results success skipped skipped skipped skipped skipped skipped success skipped \
        false false false false false false false false success \
        success success success true true true success skipped false \
        pull_request false "$ALL_CHECK_OS" >/dev/null 2>&1; then
        fail "missing Mermaid result handoff was accepted"
    fi
    echo "ok: missing Mermaid result handoff is rejected"

    local result
    for result in skipped cancelled failure missing ''; do
        expect_fail "CodeQL '$result' is not analysis evidence" \
            success skipped skipped skipped skipped skipped skipped success skipped \
            false false false false false false false "$result" success
        expect_fail "dependency review '$result' is not evidence" \
            success skipped skipped skipped skipped skipped skipped success skipped \
            false false false false false false false success "$result"
    done
    expect_fail "old handoff cannot omit both security jobs" \
        success skipped skipped skipped skipped skipped skipped success skipped \
        false false false false false false false
    codeql_self_test
    workspace_self_test
    push_and_check_os_self_test
    doctest_self_test
    windows_media_self_test
    rustfmt_self_test
    router_contract_self_test
    macos_shard_self_test

    echo "ci-required contract tests ok"
}

case "${1:-}" in
    check)
        shift
        check_results "$@"
        echo "ci-required ok"
        ;;
    check-macos)
        shift
        check_macos_results "$@"
        ;;
    test)
        if [[ "$#" -ne 1 ]]; then
            fail "test takes no additional arguments. Run 'tools/ci_required.sh test'."
            exit 1
        fi
        self_test
        ;;
    *)
        fail "unknown or missing command '${1:-}'. Use 'check' with the $CHECK_ARGUMENT_COUNT arguments documented above check_results, 'check-macos', or 'test'."
        exit 1
        ;;
esac
