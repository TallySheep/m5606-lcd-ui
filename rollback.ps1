param(
    [string]$HostIp = '192.168.1.1',
    [string]$KeyPath = ''
)

$ErrorActionPreference = 'Stop'

$sshArgs = @('-F', 'NUL', '-n', '-T', '-p', '22', '-o', 'StrictHostKeyChecking=yes', '-o', 'ConnectTimeout=6')
if ($KeyPath -ne '') {
    $sshArgs += @('-i', $KeyPath, '-o', 'IdentitiesOnly=yes', '-o', 'BatchMode=yes')
}

Write-Host "Rolling back M5606 LCD UI to stock /usr/sbin/mmi_lcd..." -ForegroundColor Cyan
& ssh.exe @sshArgs "root@$HostIp" '/mnt/data/m5606-lcd-ui/m5606-lcd-ui.sh rollback'
if ($LASTEXITCODE -ne 0) { throw "Rollback command failed (exit $LASTEXITCODE)" }

Write-Host "`nCurrent LCD UI status:" -ForegroundColor Cyan
& ssh.exe @sshArgs "root@$HostIp" '/mnt/data/m5606-lcd-ui/m5606-lcd-ui.sh status'
