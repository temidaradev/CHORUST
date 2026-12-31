import QtQuick

Item {
    id: cb
    required property var theme
    property string text: ""
    property bool checked: false
    property color swatch: "transparent"
    signal toggled()

    implicitWidth: 14 + (swatch !== "transparent" ? 9 : 0) + 5 + lbl.implicitWidth + 3
    implicitHeight: 20

    Rectangle {
        id: box
        width: 14; height: 14; radius: 2
        anchors { left: parent.left; verticalCenter: parent.verticalCenter }
        color: theme.inputBg; border.width: 1
        border.color: ma.containsMouse ? theme.hoverRing : theme.inputBorder

        Text {
            anchors.centerIn: parent
            visible: cb.checked
            text: "✓"
            color: cb.swatch !== "transparent" ? cb.swatch : cb.theme.accentText
            font { pixelSize: 11; bold: true }
        }
    }

    Rectangle {
        id: sw
        visible: cb.swatch !== "transparent"
        width: 5; height: 10
        anchors { left: box.right; leftMargin: 4; verticalCenter: parent.verticalCenter }
        color: cb.swatch; border.color: theme.bevelDeep
    }

    Text {
        id: lbl
        anchors { left: sw.visible ? sw.right : box.right; leftMargin: 4; verticalCenter: parent.verticalCenter }
        text: cb.text; color: theme.textPrimary
        font { family: "sans-serif"; pixelSize: 11 }
    }

    MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; onClicked: cb.toggled() }
}
