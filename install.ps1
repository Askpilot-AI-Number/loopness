# The installer of loopness for Windows. loopness runs in WSL2: this script checks that WSL has a
# distribution, then it runs the shell installer of the newest release in that distribution.
#
#   powershell -ExecutionPolicy Bypass -c "irm https://raw.githubusercontent.com/Askpilot-AI-Number/loopness/main/install.ps1 | iex"
#
# LOOPNESS_INSTALLER_URL gives an other installer, for example for a test (docs/release.md).

function Install-Loopness {
    $url = $env:LOOPNESS_INSTALLER_URL
    if (-not $url) {
        $url = 'https://github.com/Askpilot-AI-Number/loopness/releases/latest/download/loopness-installer.sh'
    }

    # With no `wsl` program, `& wsl` gives an error and does not change `$LASTEXITCODE`.
    # `wsl -e` fails when WSL is not installed, or when it has no distribution. The output of a
    # program in a function goes into its return value: `Out-Null` and `Out-Host` keep it out.
    $found = Get-Command wsl -ErrorAction SilentlyContinue
    if ($found) {
        & wsl -e sh -c 'exit 0' 2>$null | Out-Null
    }
    if (-not $found -or $LASTEXITCODE -ne 0) {
        Write-Host 'loopness runs in WSL2, and this computer has no WSL distribution.'
        Write-Host 'Run `wsl --install` in PowerShell as an administrator, start the new distribution 1 time, then run this installer again.'
        return 1
    }

    # The command downloads the installer to a file first: in `curl ... | sh`, the exit code is the
    # exit code of `sh`, also after a failed download. It has no `"`: Windows PowerShell 5.1 does not
    # escape a `"` in the argument of a program. The installer needs curl or wget in the distribution.
    $template = 'f=$(mktemp) || exit 1; if command -v curl >/dev/null 2>&1; then curl --proto ''=https'' --tlsv1.2 -fsSL -o $f ''{0}''; else wget -qO $f ''{0}''; fi && sh $f; s=$?; rm -f $f; exit $s'
    $script = $template -f $url
    & wsl -e sh -c $script | Out-Host
    if ($LASTEXITCODE -ne 0) {
        Write-Host "The installer of loopness failed in WSL (exit code $LASTEXITCODE)."
        return $LASTEXITCODE
    }
    Write-Host 'loopness is installed in WSL. Open WSL with `wsl`, then run `loopness`.'
    return 0
}

$code = Install-Loopness
# As a file, the script gives its exit code. With `iex`, an `exit` would close the window.
if ($PSCommandPath) {
    exit $code
}
