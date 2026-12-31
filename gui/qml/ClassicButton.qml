import QtQuick

// Authentic 2004–2009 skeuomorphic metallic / gradient beveled push button
Rectangle {
    id: btn
    required property var theme
    property string text: ""
    property bool checkable: false
    property bool checked: false
    property bool primary: false
    property bool bold: false
    property int minWidth: 54

    signal clicked()

    readonly property bool downState: ma.pressed || (checkable && checked)

    implicitWidth: Math.max(minWidth, label.implicitWidth + 18)
    implicitHeight: 24
    radius: theme.btnRadius

    border.width: 1
    border.color: ma.containsMouse && !downState ? theme.btnHoverRing : theme.btnBorder

    gradient: Gradient {
        GradientStop {
            position: 0.0
            color: btn.primary
                ? (btn.downState ? btn.theme.primaryBot : btn.theme.primaryTop)
                : (btn.downState ? btn.theme.btnPressTop : btn.theme.btnTop)
        }
        GradientStop {
            position: 0.48
            color: btn.primary
                ? btn.theme.primaryMid
                : (btn.downState ? btn.theme.btnPressTop : btn.theme.btnMid)
        }
        GradientStop {
            position: 1.0
            color: btn.primary
                ? (btn.downState ? btn.theme.primaryTop : btn.theme.primaryBot)
                : (btn.downState ? btn.theme.btnPressBot : btn.theme.btnBot)
        }
    }

    // Inner specular top highlight (classic KDE Oxygen / XP / Aqua glass lip)
    Rectangle {
        anchors.top: parent.top
        anchors.topMargin: 1
        anchors.left: parent.left
        anchors.leftMargin: 2
        anchors.right: parent.right
        anchors.rightMargin: 2
        height: 1
        color: btn.downState ? btn.theme.bevelLo : (btn.primary ? "#99ccff" : btn.theme.bevelHi)
        opacity: btn.primary ? 0.55 : 0.7
    }

    // Subtle bottom inner shadow
    Rectangle {
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 1
        anchors.left: parent.left
        anchors.leftMargin: 2
        anchors.right: parent.right
        anchors.rightMargin: 2
        height: 1
        color: btn.downState ? btn.theme.bevelHi : btn.theme.bevelLo
        opacity: 0.45
    }

    Text {
        id: label
        anchors.centerIn: parent
        anchors.horizontalCenterOffset: btn.downState ? 1 : 0
        anchors.verticalCenterOffset: btn.downState ? 1 : 0
        text: btn.text
        color: btn.primary ? btn.theme.primaryText : (btn.enabled ? btn.theme.textPrimary : btn.theme.textMuted)
        font.family: "sans-serif"
        font.pixelSize: 11
        font.bold: btn.bold || btn.primary
    }

    MouseArea {
        id: ma
        anchors.fill: parent
        hoverEnabled: true
        enabled: btn.enabled
        onClicked: btn.clicked()
    }
}
