#requires -Version 7.3
param([Parameter(Mandatory)][string]$ScriptPath)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$tokens=$null; $errors=$null
$ast=[System.Management.Automation.Language.Parser]::ParseFile($ScriptPath,[ref]$tokens,[ref]$errors)
if ($errors.Count) { throw ($errors | Out-String) }
foreach ($name in @('Require','Validate-Event','Assert-ExactTest','Tree-RelativePath','Assert-CurrentOwnerRows')) {
    $nodes=@($ast.FindAll({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq $name},$false))
    if ($nodes.Count -ne 1) { throw "Missing/ambiguous $name" }
    . ([ScriptBlock]::Create($nodes[0].Extent.Text))
}
$Base='159e99955fe2175ed19ab9ad86e0981bcad9ae22'
$Branch='agent/gh-1188-t2-hosted-advisory-20261210'
$head='a'*40; $merge='b'*40
$event=@{action='opened';pull_request=@{number=123;draft=$true;head=@{sha=$head;ref=$Branch;repo=@{full_name='gyldlab/keld'}};base=@{sha=$Base;ref='main';repo=@{full_name='gyldlab/keld'}}}}
function Check { Validate-Event $event 'refs/pull/123/merge' $merge 'gyldlab/keld' "$Base $head" }
function Reject([scriptblock]$Action) {
    $failed=$false; try { & $Action } catch { $failed=$true }
    Require $failed 'Expected refusal'
}
Check
Write-Output 'PASS valid-draft-event'
$event.pull_request.draft='true'; Reject { Check }; $event.pull_request.draft=$true
Write-Output 'PASS typed-draft'
$event.pull_request.head.repo.full_name='fork/keld'; Reject { Check }; $event.pull_request.head.repo.full_name='gyldlab/keld'
Write-Output 'PASS foreign-head'
$event.pull_request.base.sha='c'*40; Reject { Check }; $event.pull_request.base.sha=$Base
Write-Output 'PASS wrong-base'
$event.pull_request.head.ref=@('wrong',$Branch); Reject { Check }; $event.pull_request.head.ref=$Branch
Write-Output 'PASS array-identity'
Reject { Validate-Event $event 'refs/pull/124/merge' $merge 'gyldlab/keld' "$Base $head" }
Write-Output 'PASS wrong-ref'
Reject { Validate-Event $event 'refs/pull/123/merge' $merge 'gyldlab/keld' "$head $Base" }
Write-Output 'PASS reversed-parents'
$list='fixture::one: test'; $result="test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s"
Assert-ExactTest $list $result 'fixture::one' ''
Write-Output 'PASS exact-test'
Reject { Assert-ExactTest $list ($result.Replace('1 passed','0 passed')) 'fixture::one' '' }
Write-Output 'PASS zero-selection'
Reject { Assert-ExactTest "$list$([char]10)$list" $result 'fixture::one' '' }
Reject { Assert-ExactTest $list "$result$([char]10)$result" 'fixture::one' '' }
Reject { Assert-ExactTest $list $result 'fixture::one' 'required marker' }
Write-Output 'PASS ambiguous-or-missing-observable'
# Real hosted attempt 1 returned 100644 rather than the file path.
$oid='a'*40
Require ((Tree-RelativePath ("100644 blob $oid"+[char]9+'.github/workflows/ci.yml')) -ceq '.github/workflows/ci.yml') 'Git file mode must not become the path'
Require ((Tree-RelativePath ("100755 blob $oid"+[char]9+'tools/a b.sh')) -ceq 'tools/a b.sh') 'Executable path with spaces changed'
Reject { Tree-RelativePath ("100644 blob $oid"+[char]9+'../outside') }
Reject { Tree-RelativePath ("120000 blob $oid"+[char]9+'symlink') }
Reject { Tree-RelativePath ("100644 blob $oid"+[char]9+'C:\foreign') }
Write-Output 'PASS git-tree-relative-path'
$sid='S-1-5-21-1-2-3-1001'
$rows=@(foreach ($role in @('root','project','src','config','entry','renderer')) { [pscustomobject]@{role=$role;owner=$sid;reparse=$false} })
Assert-CurrentOwnerRows $sid $rows
$rows[1].owner='S-1-5-32-544'; Reject { Assert-CurrentOwnerRows $sid $rows }; $rows[1].owner=$sid
$rows[2].reparse=$true; Reject { Assert-CurrentOwnerRows $sid $rows }; $rows[2].reparse=$false
$rows[2].role='entry'; Reject { Assert-CurrentOwnerRows $sid $rows }; $rows[2].role='src'
Reject { Assert-CurrentOwnerRows $sid @() }
Write-Output 'PASS exact-temp-owner-probe-denominator'
Write-Output 'ADVISORY CONTROLS 12/12 PASS'
