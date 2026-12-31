import QtQuick

// Pure KDE 4 Oxygen Dark (2008) palette — zero theme bloat
QtObject {
    property bool darkPaper: false

    readonly property color windowBg:      "#2b2f34"
    readonly property color toolbarTop:    "#3e444b"
    readonly property color toolbarMid:    "#31363b"
    readonly property color toolbarBot:    "#262a2f"
    readonly property color bevelHi:       "#535b64"
    readonly property color bevelLo:       "#171a1d"
    readonly property color bevelDeep:     "#0e1012"

    readonly property color btnTop:        "#484f57"
    readonly property color btnMid:        "#393f46"
    readonly property color btnBot:        "#2d3238"
    readonly property color btnPressTop:   "#22262b"
    readonly property color btnPressBot:   "#31363d"
    readonly property color btnBorder:     "#191c1f"
    readonly property color hoverRing:     "#5892c8"

    readonly property color primaryTop:    "#4b82b8"
    readonly property color primaryMid:    "#316396"
    readonly property color primaryBot:    "#244e78"

    readonly property color inputBg:       "#1d2125"
    readonly property color inputBorder:   "#131619"
    readonly property color cardBg:        "#23272c"

    readonly property color textPrimary:   "#e4e7eb"
    readonly property color textMuted:     "#96a0aa"
    readonly property color accentText:    "#74b4ee"
    readonly property color dangerText:    "#e67373"
    readonly property color okText:        "#7acc7a"

    readonly property color titleTop:      "#3a5d80"
    readonly property color titleBot:      "#243c54"
    readonly property color selectBg:      "#2d5c88"
    readonly property color lcdBg:         "#101916"
    readonly property color lcdText:       "#8ee6a8"
    readonly property color lcdDim:        "#4c7a5c"

    readonly property color scorePaper:    darkPaper ? "#1b1f24" : "#f8f4e8"
    readonly property color matrixPaper:   darkPaper ? "#181c21" : "#f2efe6"
    readonly property color scoreInk:      darkPaper ? "#e2e5ea" : "#141414"
    readonly property color scoreStaff:    darkPaper ? "#6a737d" : "#2e2e2e"
    readonly property color scoreSubInk:   darkPaper ? "#98a2ad" : "#4f4f4f"
    readonly property var   voiceColors:   darkPaper
        ? ["#df8662", "#7bc97b", "#6da8e6", "#f0ece0"]
        : ["#7a1414", "#0d5c22", "#003580", "#111111"]
    readonly property color schenkerPri:   darkPaper ? "#e87868" : "#990000"
    readonly property color schenkerDesc:  darkPaper ? "#6da8e6" : "#003580"
    readonly property color schenkerBass:  darkPaper ? "#df9662" : "#6b3812"
    readonly property color playheadColor: darkPaper ? "#ff5c4d" : "#c80000"
}
