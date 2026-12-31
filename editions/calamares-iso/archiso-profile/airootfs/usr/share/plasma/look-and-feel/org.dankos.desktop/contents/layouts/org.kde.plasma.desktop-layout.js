loadTemplate("org.kde.plasma.desktop.defaultPanel")

var desktopsArray = desktopsForActivity(currentActivity());
for (var j = 0; j < desktopsArray.length; j++) {
    desktopsArray[j].wallpaperPlugin = 'org.kde.image';
}

var allPanels = panels();
for (var p = 0; p < allPanels.length; p++) {
    var panelWidgets = allPanels[p].widgets();
    for (var w = 0; w < panelWidgets.length; w++) {
        if (panelWidgets[w].type === "org.kde.plasma.kickoff") {
            panelWidgets[w].currentConfigGroup = ["General"];
            panelWidgets[w].writeConfig("icon", "dankos-logo");
            allPanels[p].addWidget("org.dankos.dankbuilder");
        }
        if (panelWidgets[w].type === "org.kde.plasma.icontasks") {
            panelWidgets[w].currentConfigGroup = ["General"];
            panelWidgets[w].writeConfig("launchers", [
                "preferred://filemanager",
                "preferred://browser",
                "applications:dankos-gamemode.desktop",
                "applications:org.kde.konsole.desktop"
            ]);
        }
    }
}
