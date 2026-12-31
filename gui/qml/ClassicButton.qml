import QtQuick

Rectangle {
    id: btn
    required property var theme
    property string text: ""
    property bool checkable: false
    property bool checked: false
    property bool primary: false
    property bool bold: false
    property int minWidth: 50
    signal clicked()

    readonly property bool down: ma.pressed || (checkable && checked)
    implicitWidth: Math.max(minWidth, lbl.implicitWidth + 16)
    implicitHeight: 24
    radius: 3
    border.width: 1
    border.color: ma.containsMouse && !down ? theme.hoverRing : theme.btnBorder

    gradient: Gradient {
        GradientStop { position: 0.0; color: btn.primary ? (btn.down ? btn.theme.primaryBot : btn.theme.primaryTop) : (btn.down ? btn.theme.btnPressTop : btn.theme.btnTop) }
        GradientStop { position: 0.5; color: btn.primary ? btn.theme.primaryMid : (btn.down ? btn.theme.btnPressTop : btn.theme.btnMid) }
        GradientStop { position: 1.0; color: btn.primary ? (btn.down ? btn.theme.primaryTop : btn.theme.primaryBot) : (btn.down ? btn.theme.btnPressBot : btn.theme.btnBot) }
    }

    Rectangle {
        anchors { top: parent.top; topMargin: 1; left: parent.left; leftMargin: 2; right: parent.right; rightMargin: 2 }
        height: 1; color: btn.down ? btn.theme.bevelLo : (btn.primary ? "#99ccff" : btn.theme.bevelHi); opacity: 0.6
    }

    Text {
        id: lbl
        anchors.centerIn: parent
        anchors.horizontalCenterOffset: btn.down ? 1 : 0
        anchors.verticalCenterOffset: btn.down ? 1 : 0
        text: btn.text
        color: btn.primary ? "#ffffff" : btn.theme.textPrimary
        font { family: "sans-serif"; pixelSize: 11; bold: btn.bold || btn.primary }
    }

    MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; onClicked: btn.clicked() }
}
