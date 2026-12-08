# Installs quickfiles for the current user only, in %LOCALAPPDATA%\Programs\quickfiles:
# a release from GitHub, added to the user's PATH, with a Start menu shortcut.
# No administrator rights needed.
#   .\install.ps1                    install or update to the latest version
#   .\install.ps1 -Version v1.2.3    install that version; "continuous" is the last build of main
#   .\install.ps1 -Uninstall         remove quickfiles; asks whether to also delete the configuration,
#                                    themes, markers and logs (the default) or keep them
# Also works without a local copy:
#   irm https://raw.githubusercontent.com/andreadev-it/quickfiles/main/packaging/windows/install.ps1 | iex
#   & ([scriptblock]::Create((irm https://raw.githubusercontent.com/andreadev-it/quickfiles/main/packaging/windows/install.ps1))) -Version v1.2.3
#   & ([scriptblock]::Create((irm https://raw.githubusercontent.com/andreadev-it/quickfiles/main/packaging/windows/install.ps1))) -Uninstall
# Written for Windows PowerShell 5.1, the one every Windows 10 and 11 has, and works in PowerShell 7 too.
param(
    [string]$Version,
    [switch]$Uninstall
)

$ErrorActionPreference = 'Stop'
# Windows PowerShell 5.1 does not always offer TLS 1.2, which GitHub requires
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
# The progress bar slows Invoke-WebRequest down by an order of magnitude in 5.1
$ProgressPreference = 'SilentlyContinue'

$Repo = 'andreadev-it/quickfiles'
# "1.2.3" is accepted for "v1.2.3"
if ($Version -match '^\d') { $Version = "v$Version" }
# Without a version, GitHub's releases/latest serves the highest one
$ReleaseUrl = if ($Version) { "https://github.com/$Repo/releases/download/$Version" } else { "https://github.com/$Repo/releases/latest/download" }
$ReleaseName = if ($Version) { $Version } else { 'latest version' }
$Asset = 'quickfiles-windows-x86_64.zip'

$InstallDir = Join-Path $env:LOCALAPPDATA 'Programs\quickfiles'
$Binary = Join-Path $InstallDir 'quickfiles.exe'
# What a terminal runs when typing 'quickfiles', since PATHEXT puts .COM before .EXE:
# it waits for quickfiles.exe, which opens without a console, and passes on its output
$Launcher = Join-Path $InstallDir 'quickfiles.com'
$Shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'quickfiles.lnk'

# Where quickfiles keeps the user's files, as the directories crate places them for
# ProjectDirs::from("it", "andreadev", "quickfiles"): configuration, keymap, themes, markers
# and recent commands in the roaming folder, logs in the local one
$VendorDirs = @(
    (Join-Path $env:APPDATA 'andreadev'),
    (Join-Path $env:LOCALAPPDATA 'andreadev')
)
$UserDirs = @($VendorDirs | ForEach-Object { Join-Path $_ 'quickfiles' })

function Get-QuickfilesProcesses {
    return @(Get-CimInstance Win32_Process -Filter "Name = 'quickfiles.exe'" |
        Where-Object { $_.ExecutablePath -and ($_.ExecutablePath -ieq $Binary) })
}

# Windows keeps a running exe locked, and the daemon runs from the same exe, so it
# must be gone before the exe can be replaced or removed. It starts again with the next window.
# The daemon may be copying or moving files, so it is never stopped without asking.
function Stop-Quickfiles {
    $running = Get-QuickfilesProcesses
    if (@($running | Where-Object { $_.CommandLine -notmatch '--daemon' }).Count -gt 0) {
        throw 'quickfiles is open: close its windows and run this script again.'
    }
    if ($running.Count -eq 0) { return }

    $choices = [System.Management.Automation.Host.ChoiceDescription[]]@(
        (New-Object System.Management.Automation.Host.ChoiceDescription '&Yes', 'Stop quickfiles and continue. Operations in progress are interrupted.'),
        (New-Object System.Management.Automation.Host.ChoiceDescription '&No', 'Leave quickfiles running and exit without changing anything.')
    )
    $message = 'quickfiles is running in the background and may have operations in progress. Stop it and continue?'
    # No is the default, so pressing Enter never interrupts an operation
    if ($Host.UI.PromptForChoice('quickfiles is running', $message, $choices, 1) -ne 0) {
        throw 'Cancelled: nothing was changed.'
    }
    foreach ($process in $running) {
        Stop-Process -Id $process.ProcessId -Force -ErrorAction SilentlyContinue
        Wait-Process -Id $process.ProcessId -Timeout 10 -ErrorAction SilentlyContinue
    }
}

# Read and written through the registry, not [Environment]::SetEnvironmentVariable, so
# entries like %USERPROFILE%\bin stay unexpanded and the value keeps its REG_EXPAND_SZ type
function Get-UserPath {
    $key = Get-Item 'HKCU:\Environment'
    $value = $key.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
    return @($value -split ';' | Where-Object { $_ -ne '' })
}

function Set-UserPath([string[]]$Entries) {
    Set-ItemProperty -Path 'HKCU:\Environment' -Name 'Path' -Value ($Entries -join ';') -Type ExpandString
    # Without the broadcast, only processes started after logging in again see the new PATH
    if (-not ('Quickfiles.Environment' -as [type])) {
        Add-Type -Namespace Quickfiles -Name Environment -MemberDefinition @'
[DllImport("user32.dll", SetLastError = true, CharSet = CharSet.Auto)]
public static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint Msg, UIntPtr wParam, string lParam, uint fuFlags, uint uTimeout, out UIntPtr lpdwResult);
'@
    }
    $HWND_BROADCAST = [IntPtr]0xffff
    $WM_SETTINGCHANGE = 0x1a
    $SMTO_ABORTIFHUNG = 0x2
    $result = [UIntPtr]::Zero
    [Quickfiles.Environment]::SendMessageTimeout($HWND_BROADCAST, $WM_SETTINGCHANGE, [UIntPtr]::Zero, 'Environment', $SMTO_ABORTIFHUNG, 5000, [ref]$result) | Out-Null
}

function Test-SamePath([string]$A, [string]$B) {
    return [Environment]::ExpandEnvironmentVariables($A).TrimEnd('\') -ieq $B.TrimEnd('\')
}

# Deleting everything is the default; without a console to ask on, the default applies
function Test-DeleteUserFiles {
    $choices = [System.Management.Automation.Host.ChoiceDescription[]]@(
        (New-Object System.Management.Automation.Host.ChoiceDescription '&Yes', 'Remove everything: the app, its configuration, themes, markers and logs.'),
        (New-Object System.Management.Automation.Host.ChoiceDescription '&No', 'Remove only the app, keeping the configuration, themes and markers for a later install.')
    )
    try {
        return $Host.UI.PromptForChoice('Uninstall quickfiles', 'Delete the configuration, themes, markers and logs too?', $choices, 0) -eq 0
    }
    catch {
        Write-Host 'No console to ask on: deleting the configuration, themes and markers too.'
        return $true
    }
}

function Uninstall-Quickfiles {
    # First, so that a cancelled stop leaves everything as it was, and so that the logs are no longer in use
    Stop-Quickfiles
    $deleteUserFiles = Test-DeleteUserFiles
    if ($deleteUserFiles) {
        foreach ($dir in $UserDirs) {
            if (Test-Path $dir) {
                Remove-Item -Recurse -Force $dir
                Write-Host "removed '$dir'"
            }
        }
        # The vendor folders only hold quickfiles: removed when nothing else is left in them
        foreach ($dir in $VendorDirs) {
            if ((Test-Path $dir) -and -not (Get-ChildItem $dir -Force)) {
                Remove-Item -Force $dir
            }
        }
    }
    foreach ($file in @($Binary, $Launcher, $Shortcut)) {
        if (Test-Path $file) {
            Remove-Item -Force $file
            Write-Host "removed '$file'"
        }
    }
    if ((Test-Path $InstallDir) -and -not (Get-ChildItem $InstallDir -Force)) {
        Remove-Item -Force $InstallDir
    }
    $path = Get-UserPath
    $kept = @($path | Where-Object { -not (Test-SamePath $_ $InstallDir) })
    if ($kept.Count -ne $path.Count) {
        Set-UserPath $kept
        Write-Host "removed '$InstallDir' from PATH"
    }
    if ($deleteUserFiles) {
        Write-Host 'quickfiles removed, with its configuration, themes and markers.'
    }
    else {
        Write-Host 'quickfiles removed; the configuration, themes and markers are kept.'
    }
}

function Install-Quickfiles {
    # x64 builds also run on ARM64 Windows, through its emulation
    if ($env:PROCESSOR_ARCHITECTURE -notin @('AMD64', 'ARM64') -and $env:PROCESSOR_ARCHITEW6432 -notin @('AMD64', 'ARM64')) {
        throw "Only x86_64 builds are available, this machine is $env:PROCESSOR_ARCHITECTURE."
    }

    $tmpDir = Join-Path ([IO.Path]::GetTempPath()) ("quickfiles-" + [Guid]::NewGuid())
    New-Item -ItemType Directory $tmpDir | Out-Null
    try {
        Write-Host "Downloading quickfiles ($ReleaseName)..."
        $zip = Join-Path $tmpDir $Asset
        try {
            Invoke-WebRequest -UseBasicParsing -Uri "$ReleaseUrl/$Asset" -OutFile $zip
        }
        catch {
            throw "Could not download quickfiles ($ReleaseName): $($_.Exception.Message) The versions are listed at https://github.com/$Repo/releases"
        }
        # Saved to a file: GitHub serves it as binary, so .Content would be a byte array
        Invoke-WebRequest -UseBasicParsing -Uri "$ReleaseUrl/$Asset.sha256" -OutFile "$zip.sha256"
        # Same format as sha256sum: the hash, two spaces, the file name
        $expected = ((Get-Content -Raw "$zip.sha256").Trim() -split '\s+')[0]
        $actual = (Get-FileHash -Algorithm SHA256 $zip).Hash
        # -ne ignores case, and the file has the hash in lowercase
        if ($actual -ne $expected) {
            throw "The download of $Asset is corrupted: its SHA-256 does not match."
        }
        Expand-Archive -Path $zip -DestinationPath $tmpDir -Force

        Stop-Quickfiles
        New-Item -ItemType Directory -Force $InstallDir | Out-Null
        Copy-Item -Force (Join-Path $tmpDir 'quickfiles.exe') $Binary
        # Versions up to 0.4.0 have only quickfiles.exe, which has its own console
        $newLauncher = Join-Path $tmpDir 'quickfiles.com'
        if (Test-Path $newLauncher) {
            Copy-Item -Force $newLauncher $Launcher
        }
        elseif (Test-Path $Launcher) {
            Remove-Item -Force $Launcher
        }
    }
    finally {
        Remove-Item -Recurse -Force $tmpDir -ErrorAction SilentlyContinue
    }

    $shell = New-Object -ComObject WScript.Shell
    $link = $shell.CreateShortcut($Shortcut)
    $link.TargetPath = $Binary
    $link.WorkingDirectory = $env:USERPROFILE
    $link.Description = 'quickfiles'
    $link.Save()

    $path = Get-UserPath
    if (-not ($path | Where-Object { Test-SamePath $_ $InstallDir })) {
        Set-UserPath ($path + $InstallDir)
        $env:Path = "$env:Path;$InstallDir"
        Write-Host "Added '$InstallDir' to PATH: terminals opened from now on can run 'quickfiles'."
    }

    Write-Host "Installed quickfiles ($ReleaseName):"
    Write-Host "  $Binary"
    if (Test-Path $Launcher) { Write-Host "  $Launcher" }
    Write-Host "  $Shortcut"
}

# Everything runs from here, so a download through a pipe cut halfway runs nothing
function Main {
    if ($Uninstall) { Uninstall-Quickfiles } else { Install-Quickfiles }
}

Main
