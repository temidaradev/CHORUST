import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Rectangle {
    id: root
    color: "#11141a"

    property bool staffMode: false
    property bool showSchenker: true
    property bool showOrnaments: true

    readonly property int minMidi: 38   // D2
    readonly property int maxMidi: 82   // Bb5
    readonly property int totalSemis: maxMidi - minMidi + 1
    readonly property int rowHeight: 14
    readonly property int keyStripWidth: 54
    readonly property int beatWidth: 68
    readonly property int headerHeight: 46
    readonly property int footerHeight: 54

    readonly property var voiceColors: ["#fab387", "#a6e3a1", "#89b4fa", "#f2cdcd"]
    readonly property var voiceNames: ["Bass", "Tenor", "Alto", "Soprano"]

    function beatCount() {
        let beats = backend.state.inputBeats
        return beats ? beats.length : 0
    }

    function isBlackKey(midi) {
        let pc = ((midi % 12) + 12) % 12
        return pc === 1 || pc === 3 || pc === 6 || pc === 8 || pc === 10
    }

    function midiLabel(midi) {
        const names = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"]
        let oct = Math.floor(midi / 12) - 1
        return names[((midi % 12) + 12) % 12] + oct
    }

    // Repaint whenever backend state, playhead, selection, or mode changes
    Connections {
        target: backend
        function onStateChanged() { canvas.requestPaint() }
        function onActiveSliceChanged() { canvas.requestPaint() }
        function onSelectedBeatChanged() { canvas.requestPaint() }
    }
    onStaffModeChanged: canvas.requestPaint()
    onShowSchenkerChanged: canvas.requestPaint()
    onShowOrnamentsChanged: canvas.requestPaint()

    Flickable {
        id: flick
        anchors.fill: parent
        clip: true
        contentWidth: Math.max(width, keyStripWidth + beatCount() * beatWidth + 60)
        contentHeight: Math.max(height, staffMode ? 620 : (headerHeight + totalSemis * rowHeight + footerHeight))
        boundsBehavior: Flickable.StopAtBounds

        ScrollBar.horizontal: ScrollBar { policy: ScrollBar.AsNeeded }
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        Canvas {
            id: canvas
            width: flick.contentWidth
            height: flick.contentHeight

            onPaint: {
                let ctx = getContext("2d")
                ctx.reset()
                ctx.fillStyle = "#11141a"
                ctx.fillRect(0, 0, width, height)

                if (root.staffMode) {
                    drawGrandStaff(ctx)
                } else {
                    drawPianoRoll(ctx)
                }
            }

            function drawPianoRoll(ctx) {
                let nBeats = root.beatCount()
                let gridW = width - keyStripWidth
                let topY = headerHeight

                // 1. Pitch rows + piano keys strip
                for (let m = maxMidi; m >= minMidi; --m) {
                    let y = topY + (maxMidi - m) * rowHeight
                    let black = isBlackKey(m)
                    let isC = ((m % 12) === 0)
                    let inSopranoBand = (m >= 60 && m <= 81)

                    // Row background
                    if (black) {
                        ctx.fillStyle = inSopranoBand ? "#161a23" : "#12151d"
                    } else {
                        ctx.fillStyle = inSopranoBand ? "#1c212c" : "#171b24"
                    }
                    ctx.fillRect(keyStripWidth, y, gridW, rowHeight)

                    // Grid horizontal line
                    ctx.strokeStyle = isC ? "#2f384b" : "#1e2330"
                    ctx.lineWidth = isC ? 1.2 : 0.6
                    ctx.beginPath()
                    ctx.moveTo(keyStripWidth, y + rowHeight)
                    ctx.lineTo(width, y + rowHeight)
                    ctx.stroke()

                    // Piano key strip on left
                    ctx.fillStyle = black ? "#1f2430" : "#2c3342"
                    ctx.fillRect(0, y, keyStripWidth - 2, rowHeight - 1)
                    if (isC || m === 69) {
                        ctx.fillStyle = m === 60 ? "#e5c07b" : "#9aa5b8"
                        ctx.font = "10px monospace"
                        ctx.fillText(midiLabel(m), 6, y + rowHeight - 3)
                    }
                }

                // Soprano editable zone boundary line (C4 = 60)
                let c4Y = topY + (maxMidi - 60 + 1) * rowHeight
                ctx.strokeStyle = "rgba(242, 205, 205, 0.25)"
                ctx.setLineDash([4, 4])
                ctx.beginPath()
                ctx.moveTo(keyStripWidth, c4Y)
                ctx.lineTo(width, c4Y)
                ctx.stroke()
                ctx.setLineDash([])

                // 2. Beat columns, measure barlines, selected highlight, fermatas
                let anacrusis = backend.state.anacrusis === true
                let skel = backend.state.skeleton || []
                let inputBeats = backend.state.inputBeats || []

                for (let b = 0; b < nBeats; ++b) {
                    let x = keyStripWidth + b * beatWidth

                    // Selected beat column highlight
                    if (b === backend.selectedBeat) {
                        ctx.fillStyle = "rgba(229, 192, 123, 0.08)"
                        ctx.fillRect(x, 0, beatWidth, height)
                    }

                    // Barline
                    let isBar = anacrusis ? (b === 1 || (b > 1 && (b - 1) % 4 === 0)) : (b % 4 === 0)
                    ctx.strokeStyle = isBar ? "#3f4b63" : "#222836"
                    ctx.lineWidth = isBar ? 1.5 : 0.8
                    ctx.beginPath()
                    ctx.moveTo(x, topY)
                    ctx.lineTo(x, topY + totalSemis * rowHeight)
                    ctx.stroke()

                    // Mid-beat eighth subdivision line
                    ctx.strokeStyle = "#1a1f2b"
                    ctx.lineWidth = 0.6
                    ctx.beginPath()
                    ctx.moveTo(x + beatWidth / 2, topY)
                    ctx.lineTo(x + beatWidth / 2, topY + totalSemis * rowHeight)
                    ctx.stroke()

                    // Beat number header
                    ctx.fillStyle = (b === backend.selectedBeat) ? "#e5c07b" : "#8b949e"
                    ctx.font = "11px monospace"
                    ctx.fillText("" + (b + 1), x + 6, 18)

                    // Fermata symbol
                    if (inputBeats[b] && inputBeats[b].fermata) {
                        ctx.fillStyle = "#e5c07b"
                        ctx.font = "bold 14px serif"
                        ctx.fillText("𝄐", x + beatWidth - 22, 20)
                    }

                    // Roman numeral chord strip at bottom
                    let footY = topY + totalSemis * rowHeight + 18
                    if (skel[b]) {
                        ctx.fillStyle = skel[b].fermata ? "#e5c07b" : "#cdd6f4"
                        ctx.font = (skel[b].fermata ? "bold " : "") + "11px monospace"
                        ctx.fillText(skel[b].roman, x + 5, footY)
                        ctx.fillStyle = "#6c788e"
                        ctx.font = "9px monospace"
                        ctx.fillText("s=" + skel[b].score, x + 5, footY + 15)
                    }
                }

                // 3. Draw SATB note bars from Time-Slice View (eighth-note resolution)
                let slices = backend.state.slices || []
                let sliceW = beatWidth / 2
                for (let v = 0; v < 4; ++v) {
                    let col = voiceColors[v]
                    let s = 0
                    while (s < slices.length) {
                        let sl = slices[s]
                        let midi = sl.pitches[v]
                        let orn = sl.ornaments[v]
                        let span = 1
                        while (s + span < slices.length && !slices[s + span].struck[v] && slices[s + span].pitches[v] === midi) {
                            span++
                        }

                        let x = keyStripWidth + s * sliceW + 2
                        let w = span * sliceW - 4
                        let y = topY + (maxMidi - midi) * rowHeight + 1
                        let h = rowHeight - 2

                        let isOrn = (orn !== "skeletal" && v < 3)
                        ctx.fillStyle = col
                        ctx.globalAlpha = (v === 3) ? 0.96 : (isOrn ? 0.78 : 0.86)
                        ctx.fillRect(x, y, Math.max(6, w), h)
                        ctx.globalAlpha = 1.0

                        // Highlight ornaments with bright gold border + marker
                        if (isOrn && root.showOrnaments) {
                            ctx.strokeStyle = "#e5c07b"
                            ctx.lineWidth = 1.5
                            ctx.strokeRect(x, y, Math.max(6, w), h)
                        }

                        // Note name inside wide notes
                        if (w >= 28) {
                            ctx.fillStyle = "#11141a"
                            ctx.font = "bold 9px monospace"
                            ctx.fillText(sl.names[v], x + 3, y + h - 2)
                        }

                        s += span
                    }
                }

                // 4. Draw Schenkerian Slurs overlay in header/footer bands
                if (root.showSchenker && backend.state.schenker) {
                    drawSchenkerArcs(ctx, backend.state.schenker.descantSlurs || [], 36, -1, "#f2cdcd")
                    drawSchenkerArcs(ctx, backend.state.schenker.bassSlurs || [], topY + totalSemis * rowHeight + 42, 1, "#fab387")
                }

                // 5. Active Playhead
                if (backend.activeSlice >= 0) {
                    let px = keyStripWidth + backend.activeSlice * sliceW + sliceW * 0.5
                    ctx.strokeStyle = "#e5c07b"
                    ctx.lineWidth = 2.5
                    ctx.beginPath()
                    ctx.moveTo(px, 0)
                    ctx.lineTo(px, height)
                    ctx.stroke()
                }
            }

            function drawSchenkerArcs(ctx, slurs, baseY, dir, color) {
                for (let i = 0; i < slurs.length; ++i) {
                    let sl = slurs[i]
                    let x0 = keyStripWidth + sl.fromBeat * beatWidth + beatWidth * 0.3
                    let x1 = keyStripWidth + sl.toBeat * beatWidth + beatWidth * 0.3
                    let isUr = sl.kind === "urlinie"
                    let arcH = (isUr ? 20 : 8 + sl.level * 4) * dir
                    ctx.strokeStyle = isUr ? "#e5c07b" : color
                    ctx.globalAlpha = isUr ? 0.95 : 0.65
                    ctx.lineWidth = isUr ? 2.2 : 1.2
                    ctx.beginPath()
                    ctx.moveTo(x0, baseY)
                    ctx.quadraticCurveTo((x0 + x1) / 2, baseY + arcH, x1, baseY)
                    ctx.stroke()
                }
                ctx.globalAlpha = 1.0
            }

            // Convert MIDI to approximate diatonic staff step (C4 = 28)
            function midiToDiatonicStep(midi) {
                const map = [0, 0, 1, 2, 2, 3, 3, 4, 5, 5, 6, 6]
                let oct = Math.floor(midi / 12) - 1
                let pc = ((midi % 12) + 12) % 12
                return oct * 7 + map[pc]
            }

            function drawGrandStaff(ctx) {
                let nBeats = root.beatCount()
                let trebleTop = 120
                let lineGap = 14
                let bassTop = trebleTop + 145
                let leftX = keyStripWidth + 24

                // Staff lines (Treble: F5..E4 = diatonic 38..30; Bass: A3..G2 = diatonic 26..18)
                ctx.strokeStyle = "#3a4358"
                ctx.lineWidth = 1.1
                for (let l = 0; l < 5; ++l) {
                    let ty = trebleTop + l * lineGap
                    let by = bassTop + l * lineGap
                    ctx.beginPath(); ctx.moveTo(20, ty); ctx.lineTo(width - 20, ty); ctx.stroke()
                    ctx.beginPath(); ctx.moveTo(20, by); ctx.lineTo(width - 20, by); ctx.stroke()
                }

                // Clef labels
                ctx.fillStyle = "#e5c07b"
                ctx.font = "bold 20px serif"
                ctx.fillText("G", 28, trebleTop + 3 * lineGap + 5)
                ctx.fillText("F", 28, bassTop + 2 * lineGap + 5)

                let skel = backend.state.skeleton || []
                let slices = backend.state.slices || []
                let anacrusis = backend.state.anacrusis === true
                let sliceW = beatWidth / 2

                function yForVoiceMidi(v, midi) {
                    let d = midiToDiatonicStep(midi)
                    if (v >= 2) {
                        // Treble clef: top line F5 = diatonic 38
                        return trebleTop + (38 - d) * (lineGap / 2)
                    } else {
                        // Bass clef: top line A3 = diatonic 26
                        return bassTop + (26 - d) * (lineGap / 2)
                    }
                }

                // Barlines + Roman numerals
                for (let b = 0; b < nBeats; ++b) {
                    let x = leftX + b * beatWidth
                    if (b === backend.selectedBeat) {
                        ctx.fillStyle = "rgba(229, 192, 123, 0.08)"
                        ctx.fillRect(x - 10, 40, beatWidth, 380)
                    }
                    let isBar = anacrusis ? (b === 1 || (b > 1 && (b - 1) % 4 === 0)) : (b % 4 === 0)
                    if (isBar && b > 0) {
                        ctx.strokeStyle = "#4c566a"
                        ctx.lineWidth = 1.2
                        ctx.beginPath()
                        ctx.moveTo(x - 14, trebleTop)
                        ctx.lineTo(x - 14, bassTop + 4 * lineGap)
                        ctx.stroke()
                    }
                    if (skel[b]) {
                        ctx.fillStyle = skel[b].fermata ? "#e5c07b" : "#cdd6f4"
                        ctx.font = (skel[b].fermata ? "bold " : "") + "12px monospace"
                        ctx.fillText(skel[b].roman, x - 6, bassTop + 4 * lineGap + 56)
                        if (skel[b].fermata) {
                            ctx.fillStyle = "#e5c07b"
                            ctx.font = "bold 16px serif"
                            ctx.fillText("𝄐", x - 4, trebleTop - 28)
                        }
                    }
                }

                // Noteheads & stems
                for (let v = 0; v < 4; ++v) {
                    let col = voiceColors[v]
                    let stemUp = (v === 3 || v === 1)
                    let s = 0
                    while (s < slices.length) {
                        let sl = slices[s]
                        let midi = sl.pitches[v]
                        let span = 1
                        while (s + span < slices.length && !slices[s + span].struck[v] && slices[s + span].pitches[v] === midi) {
                            span++
                        }
                        let nx = leftX + s * sliceW + 8
                        let ny = yForVoiceMidi(v, midi)

                        // Ledger line for middle C4
                        if (midi === 60 || midi === 61) {
                            ctx.strokeStyle = "#6c788e"
                            ctx.lineWidth = 1.2
                            ctx.beginPath()
                            ctx.moveTo(nx - 10, ny)
                            ctx.lineTo(nx + 10, ny)
                            ctx.stroke()
                        }

                        // Accidental glyph
                        let nm = sl.names[v]
                        if (nm.indexOf("#") >= 0) {
                            ctx.fillStyle = col; ctx.font = "bold 12px serif"
                            ctx.fillText("♯", nx - 15, ny + 4)
                        } else if (nm.indexOf("b") >= 0) {
                            ctx.fillStyle = col; ctx.font = "bold 12px serif"
                            ctx.fillText("♭", nx - 15, ny + 4)
                        }

                        // Notehead
                        ctx.fillStyle = col
                        ctx.beginPath()
                        ctx.ellipse(nx, ny, 5.5, 4.2, -0.3, 0, Math.PI * 2)
                        ctx.fill()

                        // Stem
                        ctx.strokeStyle = col
                        ctx.lineWidth = 1.4
                        let sx = stemUp ? (nx + 5) : (nx - 5)
                        let syEnd = stemUp ? (ny - 28) : (ny + 28)
                        ctx.beginPath()
                        ctx.moveTo(sx, ny)
                        ctx.lineTo(sx, syEnd)
                        ctx.stroke()

                        // Flag for eighth notes
                        if (span === 1) {
                            ctx.beginPath()
                            ctx.moveTo(sx, syEnd)
                            ctx.lineTo(sx + 7, stemUp ? (syEnd + 9) : (syEnd - 9))
                            ctx.stroke()
                        }

                        s += span
                    }
                }

                // Schenkerian Analysis Slurs above treble & below bass
                if (root.showSchenker && backend.state.schenker) {
                    let dSlurs = backend.state.schenker.descantSlurs || []
                    for (let i = 0; i < dSlurs.length; ++i) {
                        let sl = dSlurs[i]
                        let x0 = leftX + sl.fromBeat * beatWidth + 8
                        let x1 = leftX + sl.toBeat * beatWidth + 8
                        let isUr = sl.kind === "urlinie"
                        let baseY = trebleTop - 18
                        let arcH = -(isUr ? 44 : 14 + sl.level * 8)
                        ctx.strokeStyle = isUr ? "#e5c07b" : "#f2cdcd"
                        ctx.lineWidth = isUr ? 2.4 : 1.3
                        ctx.beginPath()
                        ctx.moveTo(x0, baseY)
                        ctx.quadraticCurveTo((x0 + x1) / 2, baseY + arcH, x1, baseY)
                        ctx.stroke()
                    }
                    let bSlurs = backend.state.schenker.bassSlurs || []
                    for (let i = 0; i < bSlurs.length; ++i) {
                        let sl = bSlurs[i]
                        let x0 = leftX + sl.fromBeat * beatWidth + 8
                        let x1 = leftX + sl.toBeat * beatWidth + 8
                        let baseY = bassTop + 4 * lineGap + 24
                        let arcH = 14 + sl.level * 8
                        ctx.strokeStyle = (sl.kind === "td" || sl.kind === "dt") ? "#e5c07b" : "#fab387"
                        ctx.lineWidth = (sl.kind === "td" || sl.kind === "dt") ? 2.0 : 1.3
                        ctx.beginPath()
                        ctx.moveTo(x0, baseY)
                        ctx.quadraticCurveTo((x0 + x1) / 2, baseY + arcH, x1, baseY)
                        ctx.stroke()
                    }
                }

                // Playhead
                if (backend.activeSlice >= 0) {
                    let px = leftX + backend.activeSlice * sliceW + 8
                    ctx.strokeStyle = "#e5c07b"
                    ctx.lineWidth = 2.5
                    ctx.beginPath(); ctx.moveTo(px, 35); ctx.lineTo(px, 420); ctx.stroke()
                }
            }

            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                onClicked: (mouse) => {
                    let nBeats = root.beatCount()
                    if (nBeats <= 0) return

                    let originX = root.staffMode ? (keyStripWidth + 24) : keyStripWidth
                    let beatIdx = Math.floor((mouse.x - originX) / beatWidth)
                    if (beatIdx < 0 || beatIdx >= nBeats) return

                    backend.selectedBeat = beatIdx

                    if (mouse.button === Qt.RightButton) {
                        backend.toggleBeatFermata(beatIdx)
                        return
                    }

                    // In Piano Roll mode, left-click inside the Soprano range (C4..A5) edits Soprano melody!
                    if (!root.staffMode && mouse.y >= headerHeight && mouse.y <= headerHeight + totalSemis * rowHeight) {
                        let midi = maxMidi - Math.floor((mouse.y - headerHeight) / rowHeight)
                        if (midi >= 60 && midi <= 81) {
                            backend.setBeatPitch(beatIdx, midi)
                        }
                    }
                }
            }
        }
    }
}
