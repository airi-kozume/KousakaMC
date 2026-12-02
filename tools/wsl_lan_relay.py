"""Forward a private Windows LAN endpoint to WSL's existing localhost listener.

Run on the Windows host: py tools/wsl_lan_relay.py 192.168.1.40/24
Stop with Ctrl+C. Supply the address and prefix of the private LAN adapter.
"""
import argparse
import asyncio
import ipaddress


async def relay(interface, listen_port, server_port):
    connections = 0

    async def pump(source, dest):
        while data := await source.read(65536):
            dest.write(data)
            await dest.drain()
        if dest.can_write_eof():
            dest.write_eof()

    async def handle(reader, writer):
        nonlocal connections
        peer = ipaddress.ip_address(writer.get_extra_info("peername")[0])
        if peer not in interface.network or connections >= 160:
            writer.close()
            return
        connections += 1
        upstream = None
        try:
            remote, upstream = await asyncio.wait_for(
                asyncio.open_connection("127.0.0.1", server_port), timeout=5)
            async with asyncio.TaskGroup() as group:
                group.create_task(pump(reader, upstream))
                group.create_task(pump(remote, writer))
        except* (OSError, TimeoutError):
            pass
        finally:
            connections -= 1
            if upstream:
                upstream.close()
            writer.close()

    server = await asyncio.start_server(handle, str(interface.ip), listen_port)
    print(f"Listening on {interface.ip}:{listen_port}, forwarding to 127.0.0.1:{server_port}", flush=True)
    async with server:
        await server.serve_forever()


if __name__ == "__main__":
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("interface", type=ipaddress.IPv4Interface)
    args.add_argument("--listen-port", type=int, default=25565)
    args.add_argument("--server-port", type=int, default=25565)
    opts = args.parse_args()
    if opts.interface.ip.is_loopback or not opts.interface.ip.is_private or opts.interface.ip.is_unspecified:
        args.error("supply the private LAN interface address and prefix")
    try:
        asyncio.run(relay(opts.interface, opts.listen_port, opts.server_port))
    except KeyboardInterrupt:
        pass
