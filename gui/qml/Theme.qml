import QtQuick

// Authentic 2004–2009 Desktop Workstation Theme Definitions:
//   0 = KDE 4 Oxygen Dark (2008)
//   1 = Windows XP Royale Noir (2006)
//   2 = Windows XP Luna Silver (2004)
//   3 = Mac OS X Tiger Brushed Metal (2006)
QtObject {
    id: theme

    // Default to KDE 4 Oxygen Dark (2008) — instantly switchable from toolbar or View menu
    property int currentIndex: 0
    property bool darkScorePaper: false

    readonly property var names: [
        "KDE 4 Oxygen Dark (2008)",
        "Windows XP Royale Noir (2006)",
        "Windows XP Luna (2004)",
        "Mac OS X Brushed Metal (2006)"
    ]

    readonly property bool isDark: currentIndex === 0 || currentIndex === 1

    // Window & chrome surfaces
    readonly property color windowBg:      ["#2b2f34", "#26282c", "#ece9d8", "#c5c8ce"][currentIndex]
    readonly property color toolbarTop:    ["#3e444b", "#3f4248", "#f9f8f4", "#dde0e5"][currentIndex]
    readonly property color toolbarMid:    ["#31363b", "#2a2c31", "#e5e3d8", "#c4c7ce"][currentIndex]
    readonly property color toolbarBot:    ["#272b30", "#1e2024", "#d5d2c5", "#aeb2ba"][currentIndex]

    // 3D bevel highlights & shadows
    readonly property color bevelHi:       ["#535b64", "#585c66", "#ffffff", "#eceef2"][currentIndex]
    readonly property color bevelLo:       ["#181b1e", "#121316", "#808080", "#6e737c"][currentIndex]
    readonly property color bevelDeep:     ["#0f1113", "#090a0c", "#404040", "#464a52"][currentIndex]

    // Raised button gradients
    readonly property color btnTop:        ["#484f57", "#484c54", "#ffffff", "#f4f5f7"][currentIndex]
    readonly property color btnMid:        ["#393f46", "#34373e", "#efede5", "#dcdedf"][currentIndex]
    readonly property color btnBot:        ["#2e3338", "#26292e", "#d8d4c7", "#c4c7cc"][currentIndex]
    readonly property color btnPressTop:   ["#23272c", "#1b1d21", "#cac6b8", "#a4a8b0"][currentIndex]
    readonly property color btnPressBot:   ["#32373e", "#2b2e34", "#e4e1d6", "#c6c9cf"][currentIndex]
    readonly property color btnBorder:     ["#1a1d20", "#141619", "#7f9db9", "#6a6e76"][currentIndex]
    readonly property color btnHoverRing:  ["#5892c8", "#e09c2b", "#e59700", "#4b8ce0"][currentIndex]

    // Primary glossy accent button (Aqua / XP / Oxygen)
    readonly property color primaryTop:    ["#4b82b8", "#4d6fa5", "#5a97e8", "#6eb6fb"][currentIndex]
    readonly property color primaryMid:    ["#316396", "#2f4e82", "#316ac5", "#2d7ce0"][currentIndex]
    readonly property color primaryBot:    ["#254f7a", "#213a63", "#2253a6", "#1d60bd"][currentIndex]
    readonly property color primaryText:   "#ffffff"

    // Sunken input / readout wells
    readonly property color inputBg:       ["#1e2226", "#181a1e", "#ffffff", "#ffffff"][currentIndex]
    readonly property color inputBorder:   ["#14171a", "#101215", "#7f9db9", "#7a7e86"][currentIndex]
    readonly property color cardBg:        ["#24282d", "#1e2025", "#f7f5ee", "#e4e6ea"][currentIndex]

    // Typography
    readonly property color textPrimary:   ["#e4e7eb", "#e8eaee", "#000000", "#111111"][currentIndex]
    readonly property color textMuted:     ["#9aa3ad", "#9ca0a8", "#4d4d4d", "#454952"][currentIndex]
    readonly property color accentText:    ["#74b4ee", "#f0b44c", "#003399", "#1855a8"][currentIndex]
    readonly property color dangerText:    ["#e67373", "#e87868", "#990000", "#990000"][currentIndex]
    readonly property color okText:        ["#7acc7a", "#82cc72", "#0b5d1e", "#106424"][currentIndex]

    // Title bar & selection
    readonly property color titleTop:      ["#3a5d80", "#3a404a", "#0a58ca", "#a8adb6"][currentIndex]
    readonly property color titleBot:      ["#253d56", "#1b1f26", "#003c9d", "#848993"][currentIndex]
    readonly property color titleText:     ["#ffffff", "#ffffff", "#ffffff", "#111111"][currentIndex]
    readonly property color selectBg:      ["#2d5c88", "#35537d", "#316ac5", "#3875d7"][currentIndex]

    // Vintage backlit LCD readout in transport bar
    readonly property color lcdBg:         ["#101916", "#14130f", "#182218", "#172026"][currentIndex]
    readonly property color lcdText:       ["#8ee6a8", "#f0c869", "#8ef08e", "#9cd8ff"][currentIndex]
    readonly property color lcdDim:        ["#4c7a5c", "#8a723b", "#4e804e", "#527894"][currentIndex]

    // Subtle era-appropriate corner radius (XP/KDE/Aqua had crisp 2–3px, never 12px pills!)
    readonly property int btnRadius:       [3, 2, 3, 4][currentIndex]

    // Score paper & ink (either classic cream parchment OR dark drafting slate)
    readonly property bool useDarkPaper:   isDark && darkScorePaper
    readonly property color scorePaper:    useDarkPaper ? "#1b1f24" : "#f8f4e8"
    readonly property color matrixPaper:   useDarkPaper ? "#181c21" : "#f2efe6"
    readonly property color scoreInk:      useDarkPaper ? "#e2e5ea" : "#141414"
    readonly property color scoreStaff:    useDarkPaper ? "#6a737d" : "#2e2e2e"
    readonly property color scoreSubInk:   useDarkPaper ? "#98a2ad" : "#4f4f4f"

    // SATB voice colors (classic drafting ink on light paper; crisp vintage phosphor/pastel-free tones on dark paper)
    readonly property var voiceColors: useDarkPaper
        ? ["#df8662", "#7bc97b", "#6da8e6", "#f0ece0"]
        : ["#7a1414", "#0d5c22", "#003580", "#111111"]

    readonly property color schenkerPrimary: useDarkPaper ? "#e87868" : "#990000"
    readonly property color schenkerDescant: useDarkPaper ? "#6da8e6" : "#003580"
    readonly property color schenkerBass:    useDarkPaper ? "#df9662" : "#6b3812"
    readonly property color playheadColor:   useDarkPaper ? "#ff5c4d" : "#c80000"
}
