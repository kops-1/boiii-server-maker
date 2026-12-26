# Run from any directory in PowerShell. Uses locked local dependencies and loopback only.
$ErrorActionPreference = 'Stop'
Push-Location (Resolve-Path (Join-Path $PSScriptRoot '../..'))
try {
    $repo = (Get-Location).Path
    $catalog = 'crates/bsm-core/src/community-gateways.json'
    $nodes = @(Get-Content -LiteralPath $catalog -Raw | ConvertFrom-Json)
    Write-Output "Scope: local mock UDP endpoints only. No game, master registration or public deployment."
    Write-Output "Base commit: $(git rev-parse HEAD) plus working tree"
    Write-Output "Catalog entries: $($nodes.Count)"
    Write-Output "Rust: $(rustc --version)"
    function Invoke-GatewayCheck([string[]]$CargoArgs) {
        Write-Output "cargo $($CargoArgs -join ' ')"
        & cargo @CargoArgs | ForEach-Object { $_.Replace($repo, '<repo>') }
        if ($LASTEXITCODE -ne 0) { throw "Check failed: cargo $($CargoArgs -join ' ')" }
    }
    Invoke-GatewayCheck @('tree','--frozen','-p','bsm-app','-i','quinn','--prefix','none')
    Invoke-GatewayCheck @('test','--frozen','-p','bsm-gateway','--lib','--','--nocapture','--test-threads=1')
    Invoke-GatewayCheck @('test','--frozen','-p','bsm-core','--lib','gateway','--','--test-threads=1')
    Invoke-GatewayCheck @('test','--frozen','-p','bsm-core','--lib','community_plan','--','--test-threads=1')
    foreach ($file in @('Cargo.lock',$catalog,'crates/bsm-core/src/public.rs','crates/bsm-core/src/gateway.rs','crates/bsm-gateway/src/lib.rs','crates/bsm-gateway/src/main.rs','crates/bsm-app/src/main_window/actions.rs')) {
        Write-Output "$((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash)  $file"
    }
} finally {
    Pop-Location
}
