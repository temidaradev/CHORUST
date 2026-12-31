import QtQuick

Item {
    id: grp
    required property var theme
    property string title: ""
    default property alias content: body.data
    implicitHeight: body.childrenRect.height + 24

    Rectangle {
        anchors { fill: parent; topMargin: 7 }
        color: "transparent"; radius: 3; border.width: 1; border.color: theme.bevelLo
        Rectangle {
            anchors { fill: parent; margins: 1 }
            color: "transparent"; radius: 2; border.width: 1; border.color: theme.bevelHi; opacity: 0.3
        }
    }

    Rectangle {
        x: 9; y: 0; width: t.implicitWidth + 8; height: 14; color: theme.windowBg
        Text { id: t; anchors.centerIn: parent; text: grp.title; color: theme.accentText; font { family: "sans-serif"; pixelSize: 11; bold: true } }
    }

    Item { id: body; anchors { top: parent.top; topMargin: 16; left: parent.left; leftMargin: 8; right: parent.right; rightMargin: 8; bottom: parent.bottom; bottomMargin: 8 } }
}
