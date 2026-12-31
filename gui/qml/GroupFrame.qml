import QtQuick

// Authentic KDE Plastik / Windows XP etched GroupBox with embedded title legend
Item {
    id: grp
    required property var theme
    property string title: ""
    default property alias content: body.data

    implicitHeight: body.childrenRect.height + 24

    // Outer etched groove border
    Rectangle {
        anchors.fill: parent
        anchors.topMargin: 7
        color: "transparent"
        radius: 3
        border.width: 1
        border.color: theme.bevelLo

        // Inner 1px highlight groove
        Rectangle {
            anchors.fill: parent
            anchors.margins: 1
            color: "transparent"
            radius: 2
            border.width: 1
            border.color: theme.bevelHi
            opacity: 0.35
        }
    }

    // Legend title cutting through top border
    Rectangle {
        x: 9; y: 0
        width: titleText.implicitWidth + 8
        height: 14
        color: theme.windowBg
        Text {
            id: titleText
            anchors.centerIn: parent
            text: grp.title
            color: theme.accentText
            font.family: "sans-serif"
            font.pixelSize: 11
            font.bold: true
        }
    }

    Item {
        id: body
        anchors.top: parent.top
        anchors.topMargin: 16
        anchors.left: parent.left
        anchors.leftMargin: 8
        anchors.right: parent.right
        anchors.rightMargin: 8
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 8
    }
}
