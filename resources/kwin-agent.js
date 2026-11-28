// Loaded by mountain-climber through org.kde.kwin.Scripting.loadScript().
// KWin has no "focused window" or "window list" D-Bus getter, so we push both.
function mountainPadReport(window) {
    var appClass = window ? String(window.resourceClass) : "";
    var caption = window ? String(window.caption) : "";
    callDBus("cc.pixel3.MountainClimber", "/Agent", "cc.pixel3.MountainClimber.Agent",
             "ActiveWindow", appClass, caption);
}

// One line per open window: "class<TAB>caption". Captions may contain tabs, so
// only the first tab counts when the app parses this.
function mountainPadWindows() {
    var windows = workspace.stackingOrder || workspace.windowList() || [];
    var lines = [];
    for (var i = 0; i < windows.length; i++) {
        var w = windows[i];
        if (!w) {
            continue;
        }
        var appClass = String(w.resourceClass || "");
        if (!appClass) {
            continue;
        }
        var caption = String(w.caption || "").replace(/[\t\r\n]+/g, " ");
        lines.push(appClass + "\t" + caption);
    }
    callDBus("cc.pixel3.MountainClimber", "/Agent", "cc.pixel3.MountainClimber.Agent",
             "Windows", lines.join("\n"));
}

workspace.windowActivated.connect(mountainPadReport);
if (workspace.windowAdded) {
    workspace.windowAdded.connect(mountainPadWindows);
}
if (workspace.windowRemoved) {
    workspace.windowRemoved.connect(mountainPadWindows);
}

mountainPadReport(workspace.activeWindow);
mountainPadWindows();
