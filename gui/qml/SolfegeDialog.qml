import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Dialog {
    id: dlg
    modal: true
    width: 600
    height: 440
    anchors.centerIn: parent
    padding: 0

    function openWithCurrent() {
        solfegeEdit.text = backend.exportSolfegeText()
        errLabel.text = ""
        open()
    }

    background: Rectangle {
        color: "#d4d0c8"
        border.color: "#404040"
        Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: "#ffffff" }
        Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.bottom: parent.bottom; width: 1; color: "#ffffff" }
    }

    contentItem: ColumnLayout {
        spacing: 0

        // Classic navy dialog title bar
        Rectangle {
            Layout.fillWidth: true
            height: 24
            color: "#000080"
            Text {
                anchors.verticalCenter: parent.verticalCenter
                anchors.left: parent.left; anchors.leftMargin: 8
                text: "CHORAL BSL Preprocessor Input (RC 12628 §2.1.2.2)"
                color: "#ffffff"
                font.family: "sans-serif"; font.pixelSize: 11; font.bold: true
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.margins: 10
            spacing: 8

            Text {
                Layout.fillWidth: true
                text: "Fixed-do solfège syntax: do/re/mi/fa/sol/la/si + optional #/b + octave (e.g. do5, fa#5, sib4), ! for fermata, (a b) for eighth-note pairs, ' for hold."
                color: "#222222"
                font.family: "sans-serif"; font.pixelSize: 11
                wrapMode: Text.WordWrap
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                color: "#ffffff"
                border.color: "#404040"

                ScrollView {
                    anchors.fill: parent
                    anchors.margins: 2
                    clip: true

                    TextArea {
                        id: solfegeEdit
                        color: "#000000"
                        font.family: "monospace"
                        font.pixelSize: 12
                        wrapMode: TextEdit.Wrap
                        background: Rectangle { color: "#ffffff" }
                    }
                }
            }

            Text {
                id: errLabel
                Layout.fillWidth: true
                color: "#990000"
                font.family: "monospace"; font.pixelSize: 10
                wrapMode: Text.WordWrap
                visible: text.length > 0
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 6
                Item { Layout.fillWidth: true }
                ClassicButton {
                    text: "Cancel"
                    minWidth: 74
                    onClicked: dlg.close()
                }
                ClassicButton {
                    text: "Harmonize"
                    bold: true
                    minWidth: 86
                    onClicked: {
                        if (backend.applySolfege(solfegeEdit.text)) {
                            dlg.close()
                        } else {
                            errLabel.text = backend.statusMessage
                        }
                    }
                }
            }
        }
    }
}
