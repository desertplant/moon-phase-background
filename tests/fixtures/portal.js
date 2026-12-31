// Service for linux-desktop.sh's private session bus.
const {Gio, GLib} = imports.gi;
const bus = Gio.DBus.session;
const loop = new GLib.MainLoop(null, false);
const xml = '<node><interface name="org.freedesktop.portal.Wallpaper">' +
    '<property name="version" type="u" access="read"/>' +
    '<method name="SetWallpaperFile"><arg type="s" direction="in"/>' +
    '<arg type="h" direction="in"/><arg type="a{sv}" direction="in"/>' +
    '<arg type="o" direction="out"/></method></interface></node>';
let count = 0;
const service = Gio.DBusExportedObject.wrapJSObject(xml, {
    version: 1,
    SetWallpaperFileAsync([parent, index, options], invocation) {
        const fd = invocation.get_message().get_unix_fd_list().get(index);
        const file = Gio.File.new_for_path('/proc/self/fd/' + fd).read(null);
        GLib.close(fd);
        const header = file.read_bytes(8, null).get_data();
        if (header[0] !== 137 || header[1] !== 80 || parent !== '' ||
            options['set-on'].unpack() !== 'background' || options['show-preview'].unpack())
            throw new Error('Bad wallpaper request');
        const path = '/org/freedesktop/portal/desktop/request/test/' + options.handle_token.unpack();
        invocation.return_value(new GLib.Variant('(o)', [path]));
        bus.emit_signal(invocation.get_sender(), path, 'org.freedesktop.portal.Request',
            'Response', new GLib.Variant('(ua{sv})', [count++, {}]));
        bus.flush_sync(null);
        if (count === 2)
            loop.quit();
    },
});
service.export(bus, '/org/freedesktop/portal/desktop');
Gio.bus_own_name_on_connection(bus, 'org.freedesktop.portal.Desktop', 0, null, null);
loop.run();
