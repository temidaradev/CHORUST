import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Dialog {
    id: dlg
    required property var theme
    modal: true; width: 600; height: 430; anchors.centerIn: parent; padding: 0
    function openWithCurrent() { ed.text = backend.exportSolfegeText(); err.text = ""; open() }

    background: Rectangle { color: theme.windowBg; border.color: theme.bevelDeep }
    contentItem: ColumnLayout {
        spacing: 0
        Rectangle {
            Layout.fillWidth: true; height: 24
            gradient: Gradient { GradientStop { position: 0; color: dlg.theme.titleTop } GradientStop { position: 1; color: dlg.theme.titleBot } }
            Text { anchors { verticalCenter: parent.verticalCenter; left: parent.left; leftMargin: 8 } text: "CHORAL BSL Solfège Input (RC 12628 §2.1.2.2)"; color: "#ffffff"; font { family: "sans-serif"; pixelSize: 11; bold: true } }
        }
        ColumnLayout {
            Layout.fillWidth: true; Layout.fillHeight: true; Layout.margins: 10; spacing: 8
            Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: dlg.theme.textMuted; font { family: "sans-serif"; pixelSize: 11 } text: "Fixed-do solfège: do/re/mi/fa/sol/la/si + #/b + octave (do5, fa#5), ! fermata, (a b) eighths, ' hold." }
            Rectangle {
                Layout.fillWidth: true; Layout.fillHeight: true; color: dlg.theme.inputBg; border.color: dlg.theme.inputBorder; radius: 2
                ScrollView { anchors { fill: parent; margins: 2 } clip: true; TextArea { id: ed; color: dlg.theme.textPrimary; font { family: "monospace"; pixelSize: 12 } wrapMode: TextEdit.Wrap; background: Rectangle { color: dlg.theme.inputBg } } }
            }
            Text { id: err; Layout.fillWidth: true; color: dlg.theme.dangerText; font { family: "monospace"; pixelSize: 10 } visible: text.length > 0; wrapMode: Text.WordWrap }
            RowLayout {
                Layout.fillWidth: true; spacing: 6; Item { Layout.fillWidth: true }
                ClassicButton { theme: dlg.theme; text: "Cancel"; minWidth: 70; onClicked: dlg.close() }
                ClassicButton { theme: dlg.theme; text: "Harmonize"; primary: true; minWidth: 84; onClicked: { if (backend.applySolfege(ed.text)) dlg.close(); else err.text = backend.statusMessage } }
            }
        }
    }
}
