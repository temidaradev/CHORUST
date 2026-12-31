import QtQuick

Item {
    id: cb
    required property var theme
    property string text: ""
    property bool checked: false
    property color swatchColor: "transparent"

    signal toggled()

    implicitWidth: 14 + (swatchColor !== "transparent" ? 10 : 0) + 5 + lbl.implicitWidth + 4
    implicitHeight: 20

    // Classic sunken checkbox well (14x14)
    Rectangle {
        id: box
        width: 14; height: 14
        anchors.left: parent.left
        anchors.verticalCenter: parent.verticalCenter
        radius: 2
        color: theme.inputBg
        border.width: 1
        border.color: ma.containsMouse ? theme.btnHoverRing : theme.inputBorder

        // Inner top shadow
        Rectangle {
            anchors.top: parent.top; anchors.topMargin: 1
            anchors.left: parent.left; anchors.leftMargin: 1
            anchors.right: parent.right; anchors.rightMargin: 1
            height: 1
            color: theme.bevelDeep
            opacity: 0.45
        }

        Canvas {
            id: checkCanvas
            anchors.fill: parent
            visible: cb.checked
            onPaint: {
                let ctx = getContext("2d")
                ctx.reset()
                ctx.strokeStyle = (cb.swatchColor !== "transparent") ? cb.swatchColor : cb.theme.accentText
                ctx.lineWidth = 2.0
                ctx.lineCap = "square"
                ctx.beginPath()
                ctx.moveTo(3, 7)
                ctx.lineTo(5.8, 10.2)
                ctx.lineTo(10.8, 3.8)
                ctx.stroke()
            }
            Connections {
                target: cb
                function onCheckedChanged() { checkCanvas.requestPaint() }
                function onSwatchColorChanged() { checkCanvas.requestPaint() }
            }
            Connections {
                target: cb.theme
                function onCurrentIndexChanged() { checkCanvas.requestPaint() }
                function onDarkScorePaperChanged() { checkCanvas.requestPaint() }
            }
        }
    }

    // Optional voice color dot/bar
    Rectangle {
        id: sw
        visible: cb.swatchColor !== "transparent"
        width: 6; height: 10
        anchors.left: box.right
        anchors.leftMargin: 4
        anchors.verticalCenter: parent.verticalCenter
        color: cb.swatchColor
        border.width: 1
        border.color: theme.bevelDeep
    }

    Text {
        id: lbl
        anchors.left: sw.visible ? sw.right : box.right
        anchors.leftMargin: 4
        anchors.verticalCenter: parent.verticalCenter
        text: cb.text
        color: theme.textPrimary
        font.family: "sans-serif"
        font.pixelSize: 11
    }

    MouseArea {
        id: ma
        anchors.fill: parent
        hoverEnabled: true
        onClicked: cb.toggled()
    }
}
