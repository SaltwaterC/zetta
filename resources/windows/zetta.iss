; The Windows installer, compiled by scripts/package-windows.ps1.
;
; It is a carrier: scripts/install-windows.ps1 installs the programs, as it
; does for `make install`, because it can replace ones that are running and put
; the old ones back if that fails. `zetta update` runs this without its windows
; and goes by the exit code.
;
; For the current user only, in a directory they can write, so that neither
; installing nor updating needs an administrator.

#ifndef Version
  #error Run scripts/package-windows.ps1 rather than compiling this directly
#endif

[Setup]
AppId={{6A0F6C0B-6A5B-4D53-9C2E-6B1D8A7B5E11}
AppName=Zetta
AppVersion={#Version}
AppVerName=Zetta {#Version}
AppPublisher=Zetta
AppPublisherURL=https://github.com/SaltwaterC/zetta
VersionInfoVersion={#NumericVersion}
DefaultDirName={localappdata}\Programs\Zetta
DisableProgramGroupPage=yes
DisableReadyPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
; Files in use are renamed out of the way, so nothing has to be closed.
CloseApplications=no
RestartApplications=no
SetupIconFile={#Repository}\assets\icons\zetta-terminal-icon.ico
UninstallDisplayIcon={app}\zetta-gui.exe
UninstallFilesDir={app}\setup
; Where a failure is explained when nobody passed /LOG.
SetupLogging=yes
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
OutputDir={#OutputDirectory}
OutputBaseFilename={#OutputName}

[Files]
Source: "{#Payload}\*"; DestDir: "{tmp}\zetta"; Flags: recursesubdirs ignoreversion
; What uninstalling needs.
Source: "{#Payload}\zetta-setup.ps1"; DestDir: "{app}\setup"; Flags: ignoreversion
Source: "{#Payload}\scripts\install-windows.ps1"; DestDir: "{app}\setup\scripts"; Flags: ignoreversion

[Run]
Filename: "{app}\zetta-gui.exe"; Description: "Open Zetta"; Flags: postinstall nowait skipifsilent unchecked; Check: Installed

[UninstallRun]
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\setup\zetta-setup.ps1"" -Action Uninstall -InstallDirectory ""{app}"""; Flags: runhidden waituntilterminated; RunOnceId: "Programs"

[Code]
var
  ProgramsExitCode: Integer;

function Installed: Boolean;
begin
  Result := ProgramsExitCode = 0;
end;

// Read once everything has run. Any other value but 0 is Setup's own.
function GetCustomSetupExitCode: Integer;
begin
  if Installed then
    Result := 0
  else
    Result := 100;
end;

procedure InstallPrograms;
var
  Parameters: String;
begin
  Parameters := '-NoProfile -ExecutionPolicy Bypass -File "' +
    ExpandConstant('{tmp}\zetta\zetta-setup.ps1') +
    '" -Action Install -InstallDirectory "' + ExpandConstant('{app}') + '"';
  // Its output goes to Setup's log, which `zetta update` shows if this fails.
  if not ExecAndLogOutput(
    ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
    Parameters, '', SW_HIDE, ewWaitUntilTerminated, ProgramsExitCode, nil) then
  begin
    Log('Could not start PowerShell: ' + SysErrorMessage(ProgramsExitCode));
    ProgramsExitCode := -1;
  end;
  if not Installed then
    SuppressibleMsgBox(
      'Zetta could not be installed. Setup''s log, in your temporary directory, says why.',
      mbCriticalError, MB_OK, IDOK);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
    InstallPrograms;
end;
