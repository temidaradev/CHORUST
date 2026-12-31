import QtQuick

Item {
    id: cb
    property string text: ""
    property bool checked: false
    property color indicatorColor: "#000000"

    signal toggled()

    implicitWidth: 16 + 5 + lbl.implicitWidth + 4
    implicitHeight: 20

    // Classic 13x13 sunken white checkbox
    Rectangle {
        id: box
        width: 13; height: 13
        anchors.left: parent.left
        anchors.verticalCenter: parent.verticalCenter
        color: "#ffffff"

        Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: "#404040" }
        Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.bottom: parent.bottom; width: 1; color: "#404040" }
        Rectangle { anchors.top: parent.top; anchors.topMargin: 1; anchors.left: parent.left; anchors.leftMargin: 1; anchors.right: parent.right; anchors.rightMargin: 1; height: 1; color: "#808080" }
        Rectangle { anchors.top: parent.top; anchors.topMargin: 1; anchors.left: parent.left; anchors.leftMargin: 1; anchors.bottom: parent.bottom; anchors.bottomMargin: 1; width: 1; color: "#808080" }
        Rectangle { anchors.bottom: parent.bottom; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: "#ffffff" }
        Rectangle { anchors.top: parent.top; anchors.right: parent.right; anchors.bottom: parent.bottom; width: 1; color: "#ffffff" }

        Canvas {
            anchors.fill: parent
            visible: cb.checked
            onPaint: {
                let ctx = getContext("2d")
                ctx.reset()
                ctx.strokeStyle = cb.indicatorColor
                ctx.lineWidth = 1.8
                ctx.beginPath()
                ctx.moveTo(3, 6.5)
                ctx.lineTo(5.5, 9.5)
                ctx.lineTo(10, 3.5)
                ctx.stroke()
            }
            Connections {
                target: cb
                function onCheckedChanged() { parent.requestPaint() }
            }
        }
    }

    Text {
        id: lbl
        anchors.left: box.right
        anchors.leftMargin: 5
        anchors.verticalCenter: parent.verticalCenter
        text: cb.text
        color: "#000000"
        font.family: "sans-serif"
        font.pixelSize: 11
    }

    MouseArea {
        anchors.fill: parent
        onClicked: cb.toggled()
    }
}
