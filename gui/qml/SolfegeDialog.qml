import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Dialog {
    id: dlg
    required property var theme
    modal: true
    width: 620
    height: 450
    anchors.centerIn: parent
    padding: 0

    function openWithCurrent() {
        solfegeEdit.text = backend.exportSolfegeText()
        errLabel.text = ""
        open()
    }

    background: Rectangle {
        color: theme.windowBg
        border.color: theme.bevelDeep
        Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: theme.bevelHi }
        Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.bottom: parent.bottom; width: 1; color: theme.bevelHi }
    }

    contentItem: ColumnLayout {
        spacing: 0

        Rectangle {
            Layout.fillWidth: true
            height: 26
            gradient: Gradient {
                GradientStop { position: 0.0; color: dlg.theme.titleTop }
                GradientStop { position: 1.0; color: dlg.theme.titleBot }
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                anchors.left: parent.left; anchors.leftMargin: 10
                text: "CHORAL BSL Preprocessor Input (RC 12628 §2.1.2.2)"
                color: dlg.theme.titleText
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
                color: dlg.theme.textMuted
                font.family: "sans-serif"; font.pixelSize: 11
                wrapMode: Text.WordWrap
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                color: dlg.theme.inputBg
                border.color: dlg.theme.inputBorder
                radius: 2

                ScrollView {
                    anchors.fill: parent
                    anchors.margins: 2
                    clip: true

                    TextArea {
                        id: solfegeEdit
                        color: dlg.theme.textPrimary
                        font.family: "monospace"
                        font.pixelSize: 12
                        wrapMode: TextEdit.Wrap
                        background: Rectangle { color: dlg.theme.inputBg }
                    }
                }
            }

            Text {
                id: errLabel
                Layout.fillWidth: true
                color: dlg.theme.dangerText
                font.family: "monospace"; font.pixelSize: 10
                wrapMode: Text.WordWrap
                visible: text.length > 0
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 6
                Item { Layout.fillWidth: true }
                ClassicButton {
                    theme: dlg.theme
                    text: "Cancel"
                    minWidth: 74
                    onClicked: dlg.close()
                }
                ClassicButton {
                    theme: dlg.theme
                    text: "Harmonize"
                    primary: true
                    minWidth: 88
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
