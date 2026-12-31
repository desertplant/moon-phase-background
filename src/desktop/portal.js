// Optional GJS helper embedded in moonback. A one-shot gdbus call cannot
// receive the portal's asynchronous decision on the same connection.
const {Gio, GLib} = imports.gi;
const bus = Gio.DBus.session;
const service = 'org.freedesktop.portal.Desktop';
const desktop = '/org/freedesktop/portal/desktop';
const wallpaper = 'org.freedesktop.portal.Wallpaper';
const request = 'org.freedesktop.portal.Request';

if (ARGV.length === 0) {
    // Detection only: no permission request and no wallpaper change.
    bus.call_sync(service, desktop, 'org.freedesktop.DBus.Properties', 'Get',
        new GLib.Variant('(ss)', [wallpaper, 'version']), null, 0, 1500, null);
} else {
    const stream = Gio.File.new_for_path(ARGV[0]).read(null);
    const files = new Gio.UnixFDList();
    const fd = files.append(stream.get_fd());
    const options = {
        'set-on': new GLib.Variant('s', 'background'),
        'show-preview': new GLib.Variant('b', false),
        'handle_token': new GLib.Variant('s', 'moonback_' + GLib.uuid_string_random().replace(/-/g, '')),
    };
    const loop = new GLib.MainLoop(null, false);
    let handle, response;
    // Subscribe before calling. The main loop processes even an immediate
    // response after we know the actual handle returned by the portal.
    bus.signal_subscribe(service, request, 'Response', null, null, 0,
        (_bus, _sender, path, _iface, _signal, params) => {
            if (path === handle) {
                [response] = params.deepUnpack();
                loop.quit();
            }
        });
    const [reply] = bus.call_with_unix_fd_list_sync(service, desktop, wallpaper,
        'SetWallpaperFile', new GLib.Variant('(sha{sv})', ['', fd, options]),
        null, 0, 5000, files, null);
    [handle] = reply.deepUnpack();
    GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 60, () => {
        loop.quit();
        return GLib.SOURCE_REMOVE;
    });
    loop.run();
    if (response === undefined) {
        bus.call_sync(service, handle, request, 'Close', null, null, 0, 1500, null);
        printerr('Wallpaper portal timed out');
    } else if (response !== 0) {
        printerr(response === 1 ? 'Wallpaper request cancelled' : 'Wallpaper request failed');
    }
    if (response !== 0)
        imports.system.exit(1);
}
