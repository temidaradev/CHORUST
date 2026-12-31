import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Rectangle {
    id: panel
    color: "#161a22"
    border.color: "#2b3240"
    border.width: 1

    readonly property color colAccent: "#e5c07b"
    readonly property color colCard: "#1d222c"
    readonly property color colBorder: "#2b3240"
    readonly property color colText: "#e6edf3"
    readonly property color colMuted: "#8b949e"

    property int activeTab: 0

    function currentBeatObj() {
        let skel = backend.state.skeleton
        if (!skel || backend.selectedBeat < 0 || backend.selectedBeat >= skel.length) return null
        return skel[backend.selectedBeat]
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 12
        spacing: 10

        // Panel title
        Text {
            text: "CHORAL 6-Viewpoint Inspector"
            color: colAccent
            font.bold: true
            font.pixelSize: 13
            font.letterSpacing: 0.6
        }

        // Tab Bar
        RowLayout {
            Layout.fillWidth: true
            spacing: 4
            Repeater {
                model: ["Beat & Stats", "Rules & Audit", "Schenker"]
                delegate: Rectangle {
                    required property string modelData
                    required property int index
                    Layout.fillWidth: true
                    height: 30; radius: 6
                    color: panel.activeTab === index ? "#2b3548" : colCard
                    border.color: panel.activeTab === index ? colAccent : colBorder
                    Text {
                        anchors.centerIn: parent
                        text: modelData
                        color: panel.activeTab === index ? colAccent : colMuted
                        font.pixelSize: 11
                        font.bold: panel.activeTab === index
                    }
                    MouseArea { anchors.fill: parent; onClicked: panel.activeTab = index }
                }
            }
        }

        // Tab 0: Selected Beat + Search Stats
        ScrollView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            visible: panel.activeTab === 0
            clip: true

            ColumnLayout {
                width: panel.width - 28
                spacing: 10

                // Search statistics card
                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: statsCol.implicitHeight + 20
                    radius: 8; color: colCard; border.color: colBorder

                    ColumnLayout {
                        id: statsCol
                        anchors.fill: parent; anchors.margins: 10; spacing: 6

                        Text { text: "SEARCH & FILL-IN METRICS"; color: colMuted; font.pixelSize: 10; font.bold: true }

                        GridLayout {
                            Layout.fillWidth: true
                            columns: 2
                            rowSpacing: 4; columnSpacing: 8

                            Text { text: "Solve time:"; color: colMuted; font.pixelSize: 11 }
                            Text {
                                text: (backend.state.elapsedMs !== undefined ? Number(backend.state.elapsedMs).toFixed(2) + " ms" : "—")
                                color: colAccent; font.pixelSize: 11; font.bold: true
                            }

                            Text { text: "Search nodes:"; color: colMuted; font.pixelSize: 11 }
                            Text {
                                text: backend.state.stats ? ("" + backend.state.stats.nodesExplored) : "—"
                                color: colText; font.pixelSize: 11
                            }

                            Text { text: "Backtracks:"; color: colMuted; font.pixelSize: 11 }
                            Text {
                                text: backend.state.stats ? ("" + backend.state.stats.backtracks) : "—"
                                color: colText; font.pixelSize: 11
                            }

                            Text { text: "Candidates tested:"; color: colMuted; font.pixelSize: 11 }
                            Text {
                                text: backend.state.stats ? ("" + backend.state.stats.candidatesGenerated) : "—"
                                color: colText; font.pixelSize: 11
                            }

                            Text { text: "Fill-in ornaments:"; color: colMuted; font.pixelSize: 11 }
                            Text {
                                text: backend.state.stats
                                    ? (backend.state.stats.passingNotes + " pass, " + backend.state.stats.suspensions + " susp, " + backend.state.stats.neighborNotes + " neigh")
                                    : "—"
                                color: "#a6e3a1"; font.pixelSize: 11
                            }
                        }
                    }
                }

                // Selected beat card
                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: beatCol.implicitHeight + 20
                    radius: 8; color: colCard; border.color: colBorder

                    ColumnLayout {
                        id: beatCol
                        anchors.fill: parent; anchors.margins: 10; spacing: 8
                        property var beat: panel.currentBeatObj()

                        RowLayout {
                            Layout.fillWidth: true
                            Text {
                                text: "BEAT #" + (backend.selectedBeat + 1)
                                color: colMuted; font.pixelSize: 10; font.bold: true
                            }
                            Item { Layout.fillWidth: true }
                            Text {
                                text: beatCol.beat ? beatCol.beat.roman : "—"
                                color: colAccent; font.pixelSize: 15; font.bold: true
                            }
                        }

                        // SATB voicing chips
                        GridLayout {
                            Layout.fillWidth: true
                            columns: 4; columnSpacing: 6
                            Repeater {
                                model: [
                                    { n: "Sop", i: 3, c: "#f2cdcd" },
                                    { n: "Alto", i: 2, c: "#89b4fa" },
                                    { n: "Tenor", i: 1, c: "#a6e3a1" },
                                    { n: "Bass", i: 0, c: "#fab387" }
                                ]
                                delegate: Rectangle {
                                    required property var modelData
                                    Layout.fillWidth: true; height: 42; radius: 6
                                    color: "#151922"; border.color: modelData.c
                                    Column {
                                        anchors.centerIn: parent
                                        Text {
                                            anchors.horizontalCenter: parent.horizontalCenter
                                            text: modelData.n; color: modelData.c; font.pixelSize: 9
                                        }
                                        Text {
                                            anchors.horizontalCenter: parent.horizontalCenter
                                            text: (beatCol.beat && beatCol.beat.names) ? beatCol.beat.names[modelData.i] : "—"
                                            color: colText; font.bold: true; font.pixelSize: 13
                                        }
                                    }
                                }
                            }
                        }

                        Text {
                            text: beatCol.beat ? ("Heuristic score: " + beatCol.beat.score + (beatCol.beat.fermata ? "  ·  Fermata cadence" : "")) : ""
                            color: colMuted; font.pixelSize: 11
                        }

                        // Active heuristics fired on this beat
                        Text { text: "ACTIVE RC12628 HEURISTICS"; color: colMuted; font.pixelSize: 10; font.bold: true }
                        Repeater {
                            model: (beatCol.beat && beatCol.beat.heuristics) ? beatCol.beat.heuristics : []
                            delegate: Rectangle {
                                required property string modelData
                                Layout.fillWidth: true
                                implicitHeight: hText.implicitHeight + 10
                                radius: 5; color: "#141821"; border.color: "#252c3b"
                                Text {
                                    id: hText
                                    anchors.fill: parent; anchors.margins: 5
                                    text: "• " + modelData
                                    color: colText; font.pixelSize: 11; wrapMode: Text.WordWrap
                                }
                            }
                        }
                    }
                }
            }
        }

        // Tab 1: Constraint rejections & Time-Slice / Melodic String Audit
        ScrollView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            visible: panel.activeTab === 1
            clip: true

            ColumnLayout {
                width: panel.width - 28
                spacing: 10

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: auditCol.implicitHeight + 20
                    radius: 8; color: colCard; border.color: colBorder

                    ColumnLayout {
                        id: auditCol
                        anchors.fill: parent; anchors.margins: 10; spacing: 6
                        Text { text: "VIEWS 3–5 VERIFICATION AUDIT"; color: colMuted; font.pixelSize: 10; font.bold: true }
                        Repeater {
                            model: backend.state.audit || []
                            delegate: Text {
                                required property string modelData
                                Layout.fillWidth: true
                                text: modelData
                                color: modelData.indexOf("0 parallel 5ths, 0 parallel 8ves, 0 voice crossings") >= 0 ? "#a6e3a1" : colText
                                font.pixelSize: 11
                                wrapMode: Text.WordWrap
                            }
                        }
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: rejCol.implicitHeight + 20
                    radius: 8; color: colCard; border.color: colBorder

                    ColumnLayout {
                        id: rejCol
                        anchors.fill: parent; anchors.margins: 10; spacing: 6
                        Text { text: "HARD CONSTRAINT PRUNING (RC12628 §1.1.6)"; color: colMuted; font.pixelSize: 10; font.bold: true }

                        Repeater {
                            model: (backend.state.stats && backend.state.stats.rejections) ? backend.state.stats.rejections : []
                            delegate: RowLayout {
                                required property var modelData
                                Layout.fillWidth: true
                                Text {
                                    text: modelData.rule
                                    color: colText; font.pixelSize: 11; font.family: "monospace"
                                    Layout.fillWidth: true; elide: Text.ElideRight
                                }
                                Text {
                                    text: "" + modelData.count
                                    color: "#f38ba8"; font.pixelSize: 11; font.bold: true
                                }
                            }
                        }
                    }
                }
            }
        }

        // Tab 2: View 6 — Schenkerian Analysis
        ScrollView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            visible: panel.activeTab === 2
            clip: true

            ColumnLayout {
                width: panel.width - 28
                spacing: 10

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: schSum.implicitHeight + 20
                    radius: 8; color: colCard; border.color: colBorder

                    ColumnLayout {
                        id: schSum
                        anchors.fill: parent; anchors.margins: 10; spacing: 6
                        Text { text: "VIEW 6 — SCHENKERIAN PARSER (RC12628 §2.2)"; color: colMuted; font.pixelSize: 10; font.bold: true }
                        Repeater {
                            model: (backend.state.schenker && backend.state.schenker.summary) ? backend.state.schenker.summary : []
                            delegate: Text {
                                required property string modelData
                                Layout.fillWidth: true
                                text: modelData
                                color: colText; font.pixelSize: 11; wrapMode: Text.WordWrap
                            }
                        }
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: descCol.implicitHeight + 20
                    radius: 8; color: colCard; border.color: colBorder

                    ColumnLayout {
                        id: descCol
                        anchors.fill: parent; anchors.margins: 10; spacing: 4
                        Text { text: "DESCANT (SOPRANO) SLURS"; color: "#f2cdcd"; font.pixelSize: 10; font.bold: true }
                        Repeater {
                            model: (backend.state.schenker && backend.state.schenker.descantSlurs) ? backend.state.schenker.descantSlurs : []
                            delegate: Text {
                                required property var modelData
                                text: modelData.label + "  [lvl " + modelData.level + "]"
                                color: modelData.kind === "urlinie" ? colAccent : colText
                                font.pixelSize: 11; font.family: "monospace"
                            }
                        }
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: bassCol.implicitHeight + 20
                    radius: 8; color: colCard; border.color: colBorder

                    ColumnLayout {
                        id: bassCol
                        anchors.fill: parent; anchors.margins: 10; spacing: 4
                        Text { text: "BASS (BASSBRECHUNG) SLURS"; color: "#fab387"; font.pixelSize: 10; font.bold: true }
                        Repeater {
                            model: (backend.state.schenker && backend.state.schenker.bassSlurs) ? backend.state.schenker.bassSlurs : []
                            delegate: Text {
                                required property var modelData
                                text: modelData.label + "  [lvl " + modelData.level + "]"
                                color: (modelData.kind === "td" || modelData.kind === "dt") ? colAccent : colText
                                font.pixelSize: 11; font.family: "monospace"
                            }
                        }
                    }
                }
            }
        }
    }
}
