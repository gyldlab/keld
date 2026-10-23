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

# A macOS auxiliary job executes three separate native/host contracts on one
# runner. A successful job alone is insufficient: GitHub reports each step's
# original outcome separately; selected steps must have run and succeeded.
# Unselected steps can be absent or skipped inside another selected job.
check_mac_aux_step() {
    local label="$1"
    local result="$2"
    local selected="$3"
    case "$selected" in
        true)
            require_success "$label" "$result"
            ;;
        false)
            if [[ -n "$result" && "$result" != skipped ]]; then
                fail "$label is unselected but reported '$result' instead of skipped/absent"
            fi
            ;;
        *)
            fail "$label has invalid router applicability '$selected'"
            ;;
    esac
}

check_mac_aux_results() {
    local job="$1" route_msrv="$2" route_workspace="$3" route_doctest="$4"
    local outcome_msrv="$5" outcome_workspace="$6" outcome_doctest="$7"
    case "$route_msrv:$route_workspace:$route_doctest" in
        false:false:false)
            if [[ "$job" != skipped ]]; then
                fail "macOS auxiliary must skip when no native contract is routed, got '$job'"
                return 1
            fi
            if [[ -n "$outcome_msrv" || -n "$outcome_workspace" || -n "$outcome_doctest" ]]; then
                fail "a skipped macOS auxiliary job must not fabricate step results"
                return 1
            fi
            ;;
        true:true:true|true:true:false|true:false:true|true:false:false|false:true:true|false:true:false|false:false:true)
            require_success "macOS auxiliary job" "$job" || return 1
            check_mac_aux_step "macOS MSRV" "$outcome_msrv" "$route_msrv" || return 1
            check_mac_aux_step "macOS workspace" "$outcome_workspace" "$route_workspace" || return 1
            check_mac_aux_step "macOS doctests" "$outcome_doctest" "$route_doctest" || return 1
            ;;
        *)
            fail "macOS auxiliary received unknown applicability '$route_msrv:$route_workspace:$route_doctest'"
            return 1
            ;;
    esac
}

# Argument layout (38): original 35 bindings preserved by position except
# #6, now the macOS auxiliary job result instead of independent MSRV; #26
# workspace is the Ubuntu+Windows matrix and #31 doctest is Windows only.
# #36-38 are macOS MSRV, workspace and doctest original step outcomes.
# Each is checked independently against its original router applicability.
readonly CHECK_ARGUMENT_COUNT=38
check_results() {
    if [[ "$#" -ne "$CHECK_ARGUMENT_COUNT" ]]; then
        fail "expected 10 routed/core job results, 8 router outputs, 3 CodeQL job results, 3 CodeQL router outputs, 1 dependency review result, workspace contracts, event and OS routes, doctests, Windows media and independent router contract test result, got $#; restore the required job's complete needs and applicability handoff."
        return
    fi

    require_success "change router" "$1" || return 1
    # This independent job is unconditionally required even if no Rust/TS/docs
    # sources changed. Its tests must not delay the router's output emission.
    require_success "independent router contract tests" "${35}" || return 1
    require_routed_result "rustfmt" "$2" "${11}" || return 1
    require_routed_result "cross-platform clippy + test" "$3" "${11}" || return 1
    require_routed_result "Bun TypeScript tests" "$4" "${12}" || return 1
    require_routed_result "Linux GUI smoke" "$5" "${13}" || return 1
    check_mac_aux_results "$6" "${14}" "${27}" "${32}" "${36}" "${37}" "${38}" || return 1
    require_routed_result "cargo-deny" "$7" "${15}" || return 1
    require_success "gitleaks" "$8" || return 1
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
    require_routed_result "workspace path and process contracts" "${26}" "${27}" || return 1
    require_push_codeql "${28}" "${22}" "${23}" "${24}" || return 1
    require_check_os "${11}" "${29}" "${30}" || return 1
    # Doctests are a Rust lane (#632): selected only within a Rust selection.
    if [[ "${32}" == true && "${11}" != true ]]; then
        fail "doctests were selected without a Rust selection; the router selects them only for Rust packages with a library target."
        return 1
    fi
    require_routed_result "doctests" "${31}" "${32}" || return 1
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

# Older self-test rows predate Mermaid (18 arguments) and per-language CodeQL
# routing (20 arguments, one always-selected CodeQL result). Widen them with
# their original meaning; only hosted check_results with all 38 is authoritative.
normalize_self_test_args() {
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
    # Rows before the doctest lane had no such job: it is skipped.
    if [[ "${#args[@]}" -eq 30 ]]; then
        args=("${args[@]}" skipped false)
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
    # Historical self-test rows encode three independent macOS job outcomes.
    # Translate only test fixtures: hosted 'check' requires ALL 38 operands.
    if [[ "${#args[@]}" -eq 35 ]]; then
        local msrv_step=skipped workspace_step=skipped doctest_step=skipped
        local msrv_route="${args[13]}" workspace_route="${args[26]}" doctest_route="${args[31]}"
        if [[ "$msrv_route" == true ]]; then
            msrv_step="${args[5]}"
        fi
        if [[ "$workspace_route" == true ]]; then
            workspace_step="${args[25]}"
        fi
        if [[ "$doctest_route" == true ]]; then
            doctest_step="${args[30]}"
        fi
        if [[ "$msrv_route" != true && ( "$workspace_route" == true || "$doctest_route" == true ) ]]; then
            args[5]=success
        fi
        if [[ "$msrv_route:$workspace_route:$doctest_route" == false:false:false ]]; then
            msrv_step='' workspace_step='' doctest_step=''
        fi
        args+=("$msrv_step" "$workspace_step" "$doctest_step")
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
    expect_pass "selected workspace contracts succeed" "${prefix[@]}" success true
    # Negative controls for the two rows above.
    expect_fail "selected workspace contracts cannot be skipped" "${prefix[@]}" skipped true
    expect_fail "unselected workspace contracts must not run" "${prefix[@]}" success false
    local result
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
    local -a rust_prefix=(success success success skipped skipped skipped skipped success skipped skipped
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
    local -a rust_row=(success success success skipped skipped skipped skipped success skipped skipped
        true false false false false false false false
        skipped skipped skipped false false false success skipped false pull_request false "$ALL_CHECK_OS")
    expect_pass "selected doctests succeed" "${rust_row[@]}" success true
    expect_pass "a Rust selection without a library package skips doctests" "${rust_row[@]}" skipped false
    # Negative controls for the two rows above.
    expect_fail "selected doctests cannot be skipped" "${rust_row[@]}" skipped true
    expect_fail "unselected doctests must not run" "${rust_row[@]}" success false
    local result
    for result in failure cancelled missing ''; do
        expect_fail "selected doctests '$result' are not evidence" "${rust_row[@]}" "$result" true
    done
    expect_fail "invalid doctest applicability is not evidence" "${rust_row[@]}" skipped missing
    # Doctests are a Rust lane: they cannot be selected without Rust.
    expect_fail "doctests selected without Rust are not evidence" \
        "${docs_only_prefix[@]}" skipped skipped skipped false false false success skipped false \
        pull_request false "$ALL_CHECK_OS" success true
    if check_results "${rust_row[@]}" success >/dev/null 2>&1; then
        fail "missing doctest route handoff was accepted"
    fi
    echo "ok: doctest applicability is checked"
}

windows_media_self_test() {
    # Rust selected, with formatting and all three native check legs present.
    # The media gate is independently routed when keld-wv is selected.
    local -a rust_row=(success success success skipped skipped skipped skipped success skipped skipped
        true false false false false false false false
        skipped skipped skipped false false false success skipped false
        pull_request false "$ALL_CHECK_OS" skipped false)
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
    if check_results "${row[@]}" >/dev/null 2>&1; then
        fail "the 34-argument hosted handoff omitting independent router contracts was accepted"
        return 1
    fi
    echo "ok: independent router contract tests cannot disappear or false-green"
}


mac_aux_self_test() {
    # All eight routing combinations: each selected macOS gate must run.
    local msrv workspace doctest status i outcome
    local -a original=("${docs_only_prefix[@]}" skipped skipped skipped false false false success
        skipped false pull_request false "$ALL_CHECK_OS" skipped false skipped false success)
    local -a normalized_args=()
    normalize_self_test_args "${original[@]}"
    local -a baseline=("${normalized_args[@]}")
    if [[ "${#baseline[@]}" -ne 38 ]]; then
        fail "macOS auxiliary fixtures must use exact 38 result arguments"
        return 1
    fi
    local -a args=()
    for msrv in false true; do
        for workspace in false true; do
            for doctest in false true; do
                args=("${baseline[@]}")
                args[13]="$msrv"
                args[26]="$workspace"
                args[31]="$doctest"
                if [[ "$msrv" == true || "$doctest" == true ]]; then
                    args[10]=true
                    args[1]=success
                    args[2]=success
                fi
                if [[ "$msrv" == true || "$workspace" == true || "$doctest" == true ]]; then
                    args[5]=success
                fi
                if [[ "$workspace" == true ]]; then
                    args[25]=success
                fi
                if [[ "$doctest" == true ]]; then
                    args[30]=success
                fi
                if [[ "$msrv" == true ]]; then
                    args[35]=success
                fi
                if [[ "$workspace" == true ]]; then
                    args[36]=success
                fi
                if [[ "$doctest" == true ]]; then
                    args[37]=success
                fi
                expect_pass "independent Mac routing $msrv/$workspace/$doctest" "${args[@]}"
                for i in 35 36 37; do
                    status="${args[i]}"
                    if [[ "$status" == success ]]; then
                        for outcome in skipped failure cancelled ''; do
                            args[i]="$outcome"
                            expect_fail "selected Mac step $i cannot be '$outcome'" "${args[@]}"
                        done
                        args[i]="$status"
                    else
                        args[i]=success
                        expect_fail "unselected Mac step $i cannot forge success" "${args[@]}"
                        args[i]="$status"
                    fi
                done
                if [[ "${args[5]}" == success ]]; then
                    args[5]=skipped
                    expect_fail "assigned Mac auxiliary job cannot disappear" "${args[@]}"
                else
                    args[5]=success
                    expect_fail "Mac auxiliary job must skip when all routes false" "${args[@]}"
                fi
            done
        done
    done
    echo "ok: every selected macOS auxiliary step is separately required"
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
    router_contract_self_test
    mac_aux_self_test

    echo "ci-required contract tests ok"
}

case "${1:-}" in
    check)
        shift
        check_results "$@"
        echo "ci-required ok"
        ;;
    test)
        if [[ "$#" -ne 1 ]]; then
            fail "test takes no additional arguments. Run 'tools/ci_required.sh test'."
            exit 1
        fi
        self_test
        ;;
    *)
        fail "unknown or missing command '${1:-}'. Use 'check' with the $CHECK_ARGUMENT_COUNT arguments documented above check_results, or 'test'."
        exit 1
        ;;
esac
