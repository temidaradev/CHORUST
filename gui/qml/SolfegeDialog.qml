import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Dialog {
    id: dlg
    title: "Original CHORAL BSL Solfège Input (RC12628 §2.1.2.2)"
    modal: true
    standardButtons: Dialog.Cancel | Dialog.Ok
    width: 620
    height: 460
    anchors.centerIn: parent

    function openWithCurrent() {
        solfegeEdit.text = backend.exportSolfegeText()
        errLabel.text = ""
        open()
    }

    onAccepted: {
        if (!backend.applySolfege(solfegeEdit.text)) {
            errLabel.text = backend.statusMessage
            open()
        }
    }

    background: Rectangle {
        color: "#181c24"
        border.color: "#2b3240"
        radius: 10
    }

    contentItem: ColumnLayout {
        spacing: 10

        Text {
            Layout.fillWidth: true
            text: "Fixed-do solfège syntax: do/re/mi/fa/sol/la/si + optional #/b + octave (e.g. do5, fa#5, sib4), ! for fermata, (a b) for eighth-note pairs, ' for hold."
            color: "#8b949e"
            font.pixelSize: 11
            wrapMode: Text.WordWrap
        }

        ScrollView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true

            TextArea {
                id: solfegeEdit
                color: "#e6edf3"
                font.family: "monospace"
                font.pixelSize: 13
                wrapMode: TextEdit.Wrap
                background: Rectangle {
                    color: "#11141a"
                    border.color: "#2b3240"
                    radius: 6
                }
            }
        }

        Text {
            id: errLabel
            Layout.fillWidth: true
            color: "#f38ba8"
            font.pixelSize: 11
            wrapMode: Text.WordWrap
            visible: text.length > 0
        }
    }
}
