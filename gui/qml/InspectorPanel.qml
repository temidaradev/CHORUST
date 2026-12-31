import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Item {
    id: panel
    required property var theme
    property int activeTab: 0

    function curBeat() { let s = backend.state.skeleton; return (s && backend.selectedBeat >= 0 && backend.selectedBeat < s.length) ? s[backend.selectedBeat] : null }
    function maxRej() { let a = (backend.state.stats && backend.state.stats.rejections) ? backend.state.stats.rejections : []; let m = 1; for (let i = 0; i < a.length; ++i) if (a[i].count > m) m = a[i].count; return m }

    ColumnLayout {
        anchors.fill: parent; spacing: 0

        Row {
            Layout.fillWidth: true; spacing: 2; z: 2
            Repeater {
                model: ["Beat & Stats", "Rules & Audit", "Schenker"]
                delegate: Rectangle {
                    required property string modelData; required property int index
                    property bool sel: panel.activeTab === index
                    width: tt.implicitWidth + 20; height: sel ? 25 : 21; y: sel ? 0 : 4; radius: 2
                    gradient: Gradient { GradientStop { position: 0; color: sel ? panel.theme.toolbarTop : panel.theme.btnMid } GradientStop { position: 1; color: sel ? panel.theme.windowBg : panel.theme.btnBot } }
                    border.color: sel ? panel.theme.bevelLo : panel.theme.btnBorder
                    Rectangle { visible: sel; anchors { top: parent.top; left: parent.left; right: parent.right } height: 2; color: panel.theme.hoverRing }
                    Rectangle { visible: sel; anchors { bottom: parent.bottom; bottomMargin: -1; left: parent.left; leftMargin: 1; right: parent.right; rightMargin: 1 } height: 2; color: panel.theme.windowBg }
                    Text { id: tt; anchors.centerIn: parent; text: modelData; color: sel ? panel.theme.textPrimary : panel.theme.textMuted; font { family: "sans-serif"; pixelSize: 11; bold: sel } }
                    MouseArea { anchors.fill: parent; onClicked: panel.activeTab = index }
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true; Layout.fillHeight: true
            color: panel.theme.windowBg; border.color: panel.theme.bevelLo

            // Tab 0
            ScrollView {
                anchors { fill: parent; margins: 8 } visible: panel.activeTab === 0; clip: true
                ColumnLayout {
                    width: panel.width - 24; spacing: 10

                    GroupFrame {
                        theme: panel.theme; title: "CHORAL Solver Metrics"; Layout.fillWidth: true
                        Rectangle {
                            width: parent.width; height: sg.implicitHeight + 12; color: panel.theme.inputBg; border.color: panel.theme.inputBorder; radius: 2
                            GridLayout {
                                id: sg; anchors { fill: parent; margins: 6 } columns: 2; rowSpacing: 3; columnSpacing: 8
                                Text { text: "Elapsed:"; color: panel.theme.textMuted; font { family: "monospace"; pixelSize: 11 } }
                                Text { text: backend.state.elapsedMs !== undefined ? (Number(backend.state.elapsedMs).toFixed(2) + " ms") : "-"; color: panel.theme.accentText; font { family: "monospace"; pixelSize: 11; bold: true } }
                                Text { text: "Nodes / BT:"; color: panel.theme.textMuted; font { family: "monospace"; pixelSize: 11 } }
                                Text { text: backend.state.stats ? (backend.state.stats.nodesExplored + " / " + backend.state.stats.backtracks) : "-"; color: panel.theme.textPrimary; font { family: "monospace"; pixelSize: 11 } }
                                Text { text: "Candidates:"; color: panel.theme.textMuted; font { family: "monospace"; pixelSize: 11 } }
                                Text { text: backend.state.stats ? ("" + backend.state.stats.candidatesGenerated) : "-"; color: panel.theme.textPrimary; font { family: "monospace"; pixelSize: 11 } }
                                Text { text: "Fill-In:"; color: panel.theme.textMuted; font { family: "monospace"; pixelSize: 11 } }
                                Text { text: backend.state.stats ? (backend.state.stats.passingNotes + " pass, " + backend.state.stats.suspensions + " susp, " + backend.state.stats.neighborNotes + " neigh") : "-"; color: panel.theme.okText; font { family: "monospace"; pixelSize: 11 } }
                            }
                        }
                    }

                    GroupFrame {
                        id: bg; theme: panel.theme; property var beat: panel.curBeat()
                        title: "Beat #" + (backend.selectedBeat + 1) + (beat ? (" — " + beat.roman) : ""); Layout.fillWidth: true
                        ColumnLayout {
                            width: parent.width; spacing: 6
                            GridLayout {
                                Layout.fillWidth: true; columns: 4; columnSpacing: 4
                                Repeater {
                                    model: [{ n: "SOP", i: 3 }, { n: "ALT", i: 2 }, { n: "TEN", i: 1 }, { n: "BAS", i: 0 }]
                                    delegate: Rectangle {
                                        required property var modelData
                                        Layout.fillWidth: true; height: 40; radius: 2; color: panel.theme.inputBg; border.color: panel.theme.inputBorder
                                        Rectangle { anchors { top: parent.top; left: parent.left; right: parent.right } height: 3; color: panel.theme.voiceColors[modelData.i] }
                                        Column {
                                            anchors.centerIn: parent; anchors.verticalCenterOffset: 2
                                            Text { anchors.horizontalCenter: parent.horizontalCenter; text: modelData.n; color: panel.theme.textMuted; font { family: "monospace"; pixelSize: 9; bold: true } }
                                            Text { anchors.horizontalCenter: parent.horizontalCenter; text: (bg.beat && bg.beat.names) ? bg.beat.names[modelData.i] : "-"; color: panel.theme.textPrimary; font { family: "monospace"; pixelSize: 12; bold: true } }
                                        }
                                    }
                                }
                            }
                            Text { text: bg.beat ? ("Score: " + bg.beat.score + (bg.beat.fermata ? "  [FERMATA]" : "")) : ""; color: panel.theme.textMuted; font { family: "monospace"; pixelSize: 10 } }
                        }
                    }

                    GroupFrame {
                        theme: panel.theme; title: "Active RC 12628 Heuristics (§1.1.7)"; Layout.fillWidth: true
                        Rectangle {
                            width: parent.width; height: Math.max(76, hc.implicitHeight + 12); color: panel.theme.inputBg; border.color: panel.theme.inputBorder; radius: 2
                            ColumnLayout {
                                id: hc; anchors { fill: parent; margins: 6 } spacing: 3; property var beat: panel.curBeat()
                                Repeater {
                                    model: (hc.beat && hc.beat.heuristics) ? hc.beat.heuristics : []
                                    delegate: Text { required property string modelData; Layout.fillWidth: true; text: "• " + modelData; color: panel.theme.textPrimary; font { family: "monospace"; pixelSize: 10 } wrapMode: Text.WordWrap }
                                }
                            }
                        }
                    }
                }
            }

            // Tab 1
            ScrollView {
                anchors { fill: parent; margins: 8 } visible: panel.activeTab === 1; clip: true
                ColumnLayout {
                    width: panel.width - 24; spacing: 10
                    GroupFrame {
                        theme: panel.theme; title: "Views 3–5 Counterpoint Audit"; Layout.fillWidth: true
                        Rectangle {
                            width: parent.width; height: ac.implicitHeight + 12; color: panel.theme.inputBg; border.color: panel.theme.inputBorder; radius: 2
                            ColumnLayout {
                                id: ac; anchors { fill: parent; margins: 6 } spacing: 4
                                Repeater {
                                    model: backend.state.audit || []
                                    delegate: Text { required property string modelData; Layout.fillWidth: true; text: modelData; color: modelData.indexOf("0 parallel 5ths, 0 parallel 8ves, 0 voice crossings") >= 0 ? panel.theme.okText : panel.theme.textPrimary; font { family: "monospace"; pixelSize: 10 } wrapMode: Text.WordWrap }
                                }
                            }
                        }
                    }
                    GroupFrame {
                        theme: panel.theme; title: "Hard Constraint Pruning (§1.1.6)"; Layout.fillWidth: true
                        Rectangle {
                            width: parent.width; height: rc.implicitHeight + 12; color: panel.theme.inputBg; border.color: panel.theme.inputBorder; radius: 2
                            ColumnLayout {
                                id: rc; anchors { fill: parent; margins: 6 } spacing: 4
                                Repeater {
                                    model: (backend.state.stats && backend.state.stats.rejections) ? backend.state.stats.rejections : []
                                    delegate: ColumnLayout {
                                        required property var modelData; Layout.fillWidth: true; spacing: 2
                                        RowLayout {
                                            Layout.fillWidth: true
                                            Text { text: modelData.rule; color: panel.theme.textPrimary; font { family: "monospace"; pixelSize: 10 } Layout.fillWidth: true; elide: Text.ElideRight }
                                            Text { text: "" + modelData.count; color: panel.theme.dangerText; font { family: "monospace"; pixelSize: 10; bold: true } }
                                        }
                                        Rectangle {
                                            Layout.fillWidth: true; height: 5; color: panel.theme.cardBg; border.color: panel.theme.bevelLo
                                            Rectangle { anchors { left: parent.left; top: parent.top; bottom: parent.bottom; margins: 1 } width: Math.max(3, (parent.width - 2) * (modelData.count / panel.maxRej())); color: panel.theme.primaryTop }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Tab 2
            ScrollView {
                anchors { fill: parent; margins: 8 } visible: panel.activeTab === 2; clip: true
                ColumnLayout {
                    width: panel.width - 24; spacing: 10
                    GroupFrame {
                        theme: panel.theme; title: "View 6 — Schenkerian Parser (§2.2)"; Layout.fillWidth: true
                        Rectangle {
                            width: parent.width; height: sc.implicitHeight + 12; color: panel.theme.inputBg; border.color: panel.theme.inputBorder; radius: 2
                            ColumnLayout { id: sc; anchors { fill: parent; margins: 6 } spacing: 4; Repeater { model: (backend.state.schenker && backend.state.schenker.summary) ? backend.state.schenker.summary : []; delegate: Text { required property string modelData; Layout.fillWidth: true; text: modelData; color: panel.theme.textPrimary; font { family: "monospace"; pixelSize: 10 } wrapMode: Text.WordWrap } } }
                        }
                    }
                    GroupFrame {
                        theme: panel.theme; title: "Descant (Soprano) Slurs"; Layout.fillWidth: true
                        Rectangle {
                            width: parent.width; height: dc.implicitHeight + 12; color: panel.theme.inputBg; border.color: panel.theme.inputBorder; radius: 2
                            ColumnLayout { id: dc; anchors { fill: parent; margins: 6 } spacing: 2; Repeater { model: (backend.state.schenker && backend.state.schenker.descantSlurs) ? backend.state.schenker.descantSlurs : []; delegate: Text { required property var modelData; text: modelData.label + " [lvl=" + modelData.level + "]"; color: modelData.kind === "urlinie" ? panel.theme.dangerText : panel.theme.accentText; font { family: "monospace"; pixelSize: 10 } } } }
                        }
                    }
                    GroupFrame {
                        theme: panel.theme; title: "Bass (Bassbrechung) Slurs"; Layout.fillWidth: true
                        Rectangle {
                            width: parent.width; height: bc.implicitHeight + 12; color: panel.theme.inputBg; border.color: panel.theme.inputBorder; radius: 2
                            ColumnLayout { id: bc; anchors { fill: parent; margins: 6 } spacing: 2; Repeater { model: (backend.state.schenker && backend.state.schenker.bassSlurs) ? backend.state.schenker.bassSlurs : []; delegate: Text { required property var modelData; text: modelData.label + " [lvl=" + modelData.level + "]"; color: (modelData.kind === "td" || modelData.kind === "dt") ? panel.theme.dangerText : panel.theme.textPrimary; font { family: "monospace"; pixelSize: 10 } } } }
                        }
                    }
                }
            }
        }
    }
}
