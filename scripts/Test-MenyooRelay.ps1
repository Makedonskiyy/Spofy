# MYRL v1 only. Does not create rooms or print the reflected client address.
param([switch]$Ethernet)
$ErrorActionPreference = 'Stop'
if ($Ethernet) {
    $nic = Get-NetIPAddress -InterfaceAlias Ethernet -AddressFamily IPv4 -AddressState Preferred |
        Where-Object { !$_.SkipAsSource } | Select-Object -First 1
    if (!$nic) { throw 'No preferred Ethernet IPv4 address' }
}
foreach ($ip in '130.61.47.123','147.224.15.4','152.67.61.235') {
    $udp = [Net.Sockets.UdpClient]::new()
    try {
        if ($Ethernet) {
            # Windows IP_UNICAST_IF takes a network-order interface index.
            $index = [Net.IPAddress]::HostToNetworkOrder([int]$nic.InterfaceIndex)
            $udp.Client.SetSocketOption([Net.Sockets.SocketOptionLevel]::IP,
                [Net.Sockets.SocketOptionName]31, $index)
            $udp.Client.Bind([Net.IPEndPoint]::new([Net.IPAddress]::Parse($nic.IPAddress),0))
        }
        $udp.Connect($ip,27019)
        if ($Ethernet -and $udp.Client.LocalEndPoint.Address.ToString() -ne $nic.IPAddress) {
            throw 'Unexpected UDP source interface'
        }
        $remote = [Net.IPEndPoint]::new([Net.IPAddress]::Any,0)
        $samples = @()
        $errorsSeen = @()
        foreach ($kind in 17,14,17,14,17) {
            $nonce = [BitConverter]::GetBytes([int](Get-Random -Minimum 1 -Maximum 2147483647))
            $stamp = [BitConverter]::GetBytes([long][Environment]::TickCount)
            [byte[]]$packet = @(77,89,82,76,1,$kind,12,0) + $nonce + $stamp
            if ($kind -eq 17) {
                $packet[6] = 16
                $packet += [byte[]](1,0,0,0)
            }
            $timer = [Diagnostics.Stopwatch]::StartNew()
            try {
                [void]$udp.Send($packet,$packet.Length)
                while ($timer.ElapsedMilliseconds -lt 900) {
                    $udp.Client.ReceiveTimeout = [Math]::Max(1, [int](900 - $timer.ElapsedMilliseconds))
                    $reply = $udp.Receive([ref]$remote)
                    $ms = $timer.ElapsedMilliseconds
                    if ($reply.Length -ge 20 -and $reply[5] -eq ($kind + 1) -and
                        [BitConverter]::ToString($reply,0,5) -eq '4D-59-52-4C-01' -and
                        [BitConverter]::ToUInt16($reply,6) -eq ($reply.Length - 8) -and
                        [BitConverter]::ToString($reply,8,12) -eq [BitConverter]::ToString($packet,8,12)) {
                        $samples += $ms
                        break
                    }
                }
            } catch {
                $errorsSeen += $_.Exception.GetBaseException().Message
            }
            Start-Sleep -Milliseconds 100
        }
        $list = 'No reply'
        $nonce = [BitConverter]::GetBytes([int](Get-Random -Minimum 1 -Maximum 2147483647))
        [byte[]]$request = @(77,89,82,76,1,23,4,0) + $nonce
        try {
            $udp.Client.ReceiveTimeout = 1000
            [void]$udp.Send($request,$request.Length)
            $reply = $udp.Receive([ref]$remote)
            if ($reply.Length -ge 15 -and [BitConverter]::ToString($reply,0,6) -eq '4D-59-52-4C-01-18' -and
                [BitConverter]::ToUInt16($reply,6) -eq ($reply.Length - 8) -and
                [BitConverter]::ToString($reply,8,4) -eq [BitConverter]::ToString($nonce)) {
                $list = 'OK'
            }
        } catch { $errorsSeen += $_.Exception.GetBaseException().Message }
        $times = @($samples | Sort-Object)
        $median = if ($times.Count) {
            ($times[[int][Math]::Floor(($times.Count-1)/2)] + $times[[int][Math]::Floor($times.Count/2)]) / 2
        }
        [pscustomobject]@{Relay=$ip; Replies="$($samples.Count)/5"; MedianMs=$median; SamplesMs=($samples -join ', '); PublicList=$list; Errors=(($errorsSeen | Sort-Object -Unique) -join ', ')}
    } finally { $udp.Dispose() }
}
