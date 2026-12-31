import QtQuick
import QtQuick.Controls

// Sunken 3D score viewport: Engraved Grand Staff (curly brace, vector clefs, beamed 8ths, Schenker slurs)
// + Classic Matrix Roll editor with live hover pitch crosshair & auto-scrolling playhead
Rectangle {
    id: root
    required property var theme
    color: theme.scorePaper

    property bool staffMode: true
    property bool showSchenker: true
    property bool showOrnaments: true
    property string hoverInfo: ""
    property int hoverBeat: -1
    property int hoverMidi: -1

    readonly property int minMidi: 38   // D2
    readonly property int maxMidi: 82   // Bb5
    readonly property int totalSemis: maxMidi - minMidi + 1
    readonly property int rowHeight: 14
    readonly property int keyStripWidth: 56
    readonly property int beatWidth: 68
    readonly property int headerHeight: 48
    readonly property int footerHeight: 58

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

    function ensurePlayheadVisible() {
        if (backend.activeSlice < 0) return
        let originX = staffMode ? 96 : keyStripWidth
        let px = originX + backend.activeSlice * (beatWidth / 2)
        if (px < flick.contentX + 60 || px > flick.contentX + flick.width - 120) {
            let target = Math.max(0, Math.min(px - flick.width * 0.28, flick.contentWidth - flick.width))
            flick.contentX = target
        }
    }

    Connections {
        target: backend
        function onStateChanged() { canvas.requestPaint() }
        function onActiveSliceChanged() { ensurePlayheadVisible(); canvas.requestPaint() }
        function onSelectedBeatChanged() { canvas.requestPaint() }
    }
    Connections {
        target: root.theme
        function onCurrentIndexChanged() { canvas.requestPaint() }
        function onDarkScorePaperChanged() { canvas.requestPaint() }
    }
    onStaffModeChanged: canvas.requestPaint()
    onShowSchenkerChanged: canvas.requestPaint()
    onShowOrnamentsChanged: canvas.requestPaint()

    // Classic 2px sunken 3D frame around score viewport
    Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: theme.bevelDeep; z: 10 }
    Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.bottom: parent.bottom; width: 1; color: theme.bevelDeep; z: 10 }
    Rectangle { anchors.top: parent.top; anchors.topMargin: 1; anchors.left: parent.left; anchors.leftMargin: 1; anchors.right: parent.right; anchors.rightMargin: 1; height: 1; color: theme.bevelLo; z: 10 }
    Rectangle { anchors.top: parent.top; anchors.topMargin: 1; anchors.left: parent.left; anchors.leftMargin: 1; anchors.bottom: parent.bottom; anchors.bottomMargin: 1; width: 1; color: theme.bevelLo; z: 10 }
    Rectangle { anchors.bottom: parent.bottom; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: theme.bevelHi; z: 10 }
    Rectangle { anchors.top: parent.top; anchors.right: parent.right; anchors.bottom: parent.bottom; width: 1; color: theme.bevelHi; z: 10 }

    Flickable {
        id: flick
        anchors.fill: parent
        anchors.margins: 2
        clip: true
        contentWidth: Math.max(width, (staffMode ? 96 : keyStripWidth) + beatCount() * beatWidth + 90)
        contentHeight: Math.max(height, staffMode ? 600 : (headerHeight + totalSemis * rowHeight + footerHeight))
        boundsBehavior: Flickable.StopAtBounds

        ScrollBar.horizontal: ScrollBar { policy: ScrollBar.AlwaysOn }
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        Canvas {
            id: canvas
            width: flick.contentWidth
            height: flick.contentHeight

            onPaint: {
                let ctx = getContext("2d")
                ctx.reset()
                ctx.fillStyle = root.staffMode ? root.theme.scorePaper : root.theme.matrixPaper
                ctx.fillRect(0, 0, width, height)

                if (root.staffMode) {
                    drawGrandStaff(ctx)
                } else {
                    drawMatrixRoll(ctx)
                }
            }

            function midiToDiatonicStep(midi) {
                const map = [0, 0, 1, 2, 2, 3, 3, 4, 5, 5, 6, 6]
                let oct = Math.floor(midi / 12) - 1
                let pc = ((midi % 12) + 12) % 12
                return oct * 7 + map[pc]
            }

            // Crisp vector curly piano brace `{`
            function drawCurlyBrace(ctx, x, topY, botY, ink) {
                let midY = (topY + botY) * 0.5
                ctx.strokeStyle = ink
                ctx.lineWidth = 2.0
                ctx.beginPath()
                ctx.moveTo(x + 8, topY)
                ctx.bezierCurveTo(x - 2, topY + 26, x + 7, midY - 16, x - 4, midY)
                ctx.bezierCurveTo(x + 7, midY + 16, x - 2, botY - 26, x + 8, botY)
                ctx.stroke()
            }

            // Clean vector Treble G-clef
            function drawTrebleClef(ctx, x, trebleTop, lineGap, ink) {
                let gLine = trebleTop + 3 * lineGap
                ctx.strokeStyle = ink
                ctx.lineWidth = 1.7
                ctx.beginPath()
                // Bottom hook up through center stem to top loop
                ctx.moveTo(x - 3, trebleTop + 5.1 * lineGap)
                ctx.quadraticCurveTo(x + 4, trebleTop + 5.4 * lineGap, x + 3, trebleTop + 4.4 * lineGap)
                ctx.lineTo(x + 1, trebleTop - 1.1 * lineGap)
                ctx.bezierCurveTo(x + 9, trebleTop - 1.3 * lineGap, x + 11, trebleTop + 0.8 * lineGap, x - 4, trebleTop + 2.3 * lineGap)
                ctx.bezierCurveTo(x - 11, trebleTop + 3.2 * lineGap, x - 4, trebleTop + 4.3 * lineGap, x + 5, trebleTop + 3.8 * lineGap)
                ctx.bezierCurveTo(x + 11, trebleTop + 3.4 * lineGap, x + 9, trebleTop + 2.2 * lineGap, x + 2, gLine - 3)
                ctx.bezierCurveTo(x - 4, gLine - 2, x - 4, gLine + 5, x + 2, gLine + 4)
                ctx.stroke()
            }

            // Clean vector Bass F-clef
            function drawBassClef(ctx, x, bassTop, lineGap, ink) {
                let fLine = bassTop + lineGap
                ctx.fillStyle = ink
                ctx.strokeStyle = ink
                ctx.lineWidth = 2.0
                // Starting bulb on F line
                ctx.beginPath()
                ctx.arc(x - 2, fLine, 3.3, 0, Math.PI * 2)
                ctx.fill()
                // Arch curving right & down
                ctx.beginPath()
                ctx.moveTo(x - 2, fLine)
                ctx.bezierCurveTo(x - 2, bassTop - 2, x + 11, bassTop - 1, x + 10, bassTop + 1.4 * lineGap)
                ctx.bezierCurveTo(x + 9, bassTop + 2.8 * lineGap, x + 1, bassTop + 3.5 * lineGap, x - 5, bassTop + 3.9 * lineGap)
                ctx.stroke()
                // Two dots flanking the F line
                ctx.beginPath(); ctx.arc(x + 14, fLine - 4.5, 1.9, 0, Math.PI * 2); ctx.fill()
                ctx.beginPath(); ctx.arc(x + 14, fLine + 4.5, 1.9, 0, Math.PI * 2); ctx.fill()
            }

            function drawGrandStaff(ctx) {
                let nBeats = root.beatCount()
                let trebleTop = 152
                let lineGap = 13
                let bassTop = trebleTop + 142
                let leftX = 96
                let vc = root.theme.voiceColors

                // Engraved Score Header
                ctx.fillStyle = root.theme.scoreInk
                ctx.font = "bold 17px serif"
                ctx.fillText(backend.state.title || "Chorale", 30, 34)
                ctx.fillStyle = root.theme.scoreSubInk
                ctx.font = "italic 11px serif"
                let keyLbl = (backend.state.isMinor ? "A minor" : "C major") +
                    "  —  CHORUST (clean-room implementation of K. Ebcioğlu's CHORAL, RC 12628)"
                ctx.fillText(keyLbl, 30, 52)

                // Voice ink legend
                let legend = [
                    { t: "Soprano", c: vc[3] },
                    { t: "Alto", c: vc[2] },
                    { t: "Tenor", c: vc[1] },
                    { t: "Bass", c: vc[0] }
                ]
                for (let k = 0; k < 4; ++k) {
                    let lx = 30 + k * 78
                    ctx.fillStyle = legend[k].c
                    ctx.fillRect(lx, 62, 10, 8)
                    ctx.fillStyle = root.theme.scoreSubInk
                    ctx.font = "10px sans-serif"
                    ctx.fillText(legend[k].t, lx + 14, 70)
                }

                let rightX = Math.max(width - 28, leftX + nBeats * beatWidth + 24)
                // Brace + Left System Barline
                drawCurlyBrace(ctx, 18, trebleTop, bassTop + 4 * lineGap, root.theme.scoreInk)
                ctx.strokeStyle = root.theme.scoreInk
                ctx.lineWidth = 1.8
                ctx.beginPath()
                ctx.moveTo(28, trebleTop)
                ctx.lineTo(28, bassTop + 4 * lineGap)
                ctx.stroke()

                // 5 Treble + 5 Bass Staff Lines
                ctx.strokeStyle = root.theme.scoreStaff
                ctx.lineWidth = 1.0
                for (let l = 0; l < 5; ++l) {
                    let ty = trebleTop + l * lineGap
                    let by = bassTop + l * lineGap
                    ctx.beginPath(); ctx.moveTo(28, ty); ctx.lineTo(rightX, ty); ctx.stroke()
                    ctx.beginPath(); ctx.moveTo(28, by); ctx.lineTo(rightX, by); ctx.stroke()
                }

                // Final Double Barline
                ctx.strokeStyle = root.theme.scoreInk
                ctx.lineWidth = 1.0
                ctx.beginPath(); ctx.moveTo(rightX - 5, trebleTop); ctx.lineTo(rightX - 5, bassTop + 4 * lineGap); ctx.stroke()
                ctx.lineWidth = 3.0
                ctx.beginPath(); ctx.moveTo(rightX, trebleTop); ctx.lineTo(rightX, bassTop + 4 * lineGap); ctx.stroke()

                // Vector Clefs + Common Time Signature
                drawTrebleClef(ctx, 43, trebleTop, lineGap, root.theme.scoreInk)
                drawBassClef(ctx, 42, bassTop, lineGap, root.theme.scoreInk)

                ctx.fillStyle = root.theme.scoreInk
                ctx.font = "bold 20px serif"
                ctx.fillText("C", 68, trebleTop + 2.55 * lineGap)
                ctx.fillText("C", 68, bassTop + 2.55 * lineGap)

                let skel = backend.state.skeleton || []
                let slices = backend.state.slices || []
                let anacrusis = backend.state.anacrusis === true
                let sliceW = beatWidth / 2

                function yForVoiceMidi(v, midi) {
                    let d = midiToDiatonicStep(midi)
                    return (v >= 2)
                        ? trebleTop + (38 - d) * (lineGap / 2)
                        : bassTop + (26 - d) * (lineGap / 2)
                }

                // Beat columns, barlines, fermatas, Roman numerals
                for (let b = 0; b < nBeats; ++b) {
                    let x = leftX + b * beatWidth

                    if (b === backend.selectedBeat) {
                        ctx.fillStyle = root.theme.useDarkPaper ? "rgba(109, 168, 230, 0.12)" : "rgba(0, 60, 140, 0.08)"
                        ctx.fillRect(x - 10, trebleTop - 55, beatWidth, (bassTop + 4 * lineGap) - trebleTop + 140)
                    }

                    let isBar = anacrusis ? (b === 1 || (b > 1 && (b - 1) % 4 === 0)) : (b % 4 === 0)
                    if (isBar && b > 0) {
                        ctx.strokeStyle = root.theme.scoreStaff
                        ctx.lineWidth = 1.1
                        ctx.beginPath()
                        ctx.moveTo(x - 14, trebleTop)
                        ctx.lineTo(x - 14, bassTop + 4 * lineGap)
                        ctx.stroke()
                    }

                    // Beat number
                    ctx.fillStyle = (b === backend.selectedBeat) ? root.theme.accentText : root.theme.scoreSubInk
                    ctx.font = "9px monospace"
                    ctx.fillText("" + (b + 1), x + 4, trebleTop - 42)

                    if (skel[b]) {
                        if (skel[b].fermata) {
                            ctx.strokeStyle = root.theme.scoreInk
                            ctx.lineWidth = 1.4
                            ctx.beginPath()
                            ctx.arc(x + 8, trebleTop - 22, 8, Math.PI, 0, false)
                            ctx.stroke()
                            ctx.fillStyle = root.theme.scoreInk
                            ctx.beginPath()
                            ctx.arc(x + 8, trebleTop - 23, 1.8, 0, Math.PI * 2)
                            ctx.fill()
                        }

                        ctx.fillStyle = skel[b].fermata ? root.theme.schenkerPrimary : root.theme.scoreInk
                        ctx.font = (skel[b].fermata ? "bold " : "") + "12px serif"
                        ctx.fillText(skel[b].roman, x - 4, bassTop + 4 * lineGap + 64)
                    }
                }

                // Draw engraved SATB notes with beamed eighth-note pairs!
                for (let v = 0; v < 4; ++v) {
                    let col = vc[v]
                    let stemUp = (v === 3 || v === 1)

                    // Collect note events for this voice so we can beam eighth pairs within a beat
                    let events = []
                    let s = 0
                    while (s < slices.length) {
                        let sl = slices[s]
                        let midi = sl.pitches[v]
                        let span = 1
                        while (s + span < slices.length && !slices[s + span].struck[v] && slices[s + span].pitches[v] === midi) {
                            span++
                        }
                        events.push({
                            slice: s,
                            beat: sl.beat,
                            span: span,
                            midi: midi,
                            name: sl.names[v],
                            orn: sl.ornaments[v],
                            nx: leftX + s * sliceW + 8,
                            ny: yForVoiceMidi(v, midi)
                        })
                        s += span
                    }

                    // Draw noteheads, ledger lines, accidentals, stems & beams
                    for (let eIdx = 0; eIdx < events.length; ++eIdx) {
                        let ev = events[eIdx]
                        let nx = ev.nx
                        let ny = ev.ny
                        let d = midiToDiatonicStep(ev.midi)

                        // Ledger lines
                        ctx.strokeStyle = root.theme.scoreStaff
                        ctx.lineWidth = 1.0
                        if (v >= 2) {
                            for (let ld = 28; ld >= d; ld -= 2) {
                                let ly = trebleTop + (38 - ld) * (lineGap / 2)
                                ctx.beginPath(); ctx.moveTo(nx - 9, ly); ctx.lineTo(nx + 9, ly); ctx.stroke()
                            }
                            for (let ld = 40; ld <= d; ld += 2) {
                                let ly = trebleTop + (38 - ld) * (lineGap / 2)
                                ctx.beginPath(); ctx.moveTo(nx - 9, ly); ctx.lineTo(nx + 9, ly); ctx.stroke()
                            }
                        } else {
                            for (let ld = 28; ld <= d; ld += 2) {
                                let ly = bassTop + (26 - ld) * (lineGap / 2)
                                ctx.beginPath(); ctx.moveTo(nx - 9, ly); ctx.lineTo(nx + 9, ly); ctx.stroke()
                            }
                            for (let ld = 16; ld >= d; ld -= 2) {
                                let ly = bassTop + (26 - ld) * (lineGap / 2)
                                ctx.beginPath(); ctx.moveTo(nx - 9, ly); ctx.lineTo(nx + 9, ly); ctx.stroke()
                            }
                        }

                        // Accidental
                        if (ev.name.indexOf("#") >= 0) {
                            ctx.fillStyle = col; ctx.font = "bold 12px serif"
                            ctx.fillText("♯", nx - 15, ny + 4)
                        } else if (ev.name.indexOf("b") >= 0) {
                            ctx.fillStyle = col; ctx.font = "bold 12px serif"
                            ctx.fillText("♭", nx - 15, ny + 4)
                        }

                        // Notehead
                        ctx.fillStyle = col
                        ctx.beginPath()
                        ctx.ellipse(nx, ny, 5.2, 3.8, -0.32, 0, Math.PI * 2)
                        ctx.fill()

                        // Ornament box marker
                        if (root.showOrnaments && v < 3 && ev.orn !== "skeletal") {
                            ctx.strokeStyle = root.theme.useDarkPaper ? "#e0b048" : "#996600"
                            ctx.lineWidth = 0.9
                            ctx.strokeRect(nx - 7, ny - 6, 14, 12)
                        }

                        // Check if this eighth note beams with the next eighth note in the same beat
                        let canBeamNext = (ev.span === 1) && (eIdx + 1 < events.length) &&
                            (events[eIdx + 1].span === 1) && (events[eIdx + 1].beat === ev.beat) &&
                            (ev.slice % 2 === 0)
                        let beamedWithPrev = (ev.span === 1) && (eIdx > 0) &&
                            (events[eIdx - 1].span === 1) && (events[eIdx - 1].beat === ev.beat) &&
                            (events[eIdx - 1].slice % 2 === 0)

                        ctx.strokeStyle = col
                        ctx.lineWidth = 1.25
                        let sx = stemUp ? (nx + 4.8) : (nx - 4.8)
                        let syEnd = stemUp ? (ny - 28) : (ny + 28)

                        if (canBeamNext) {
                            let ev2 = events[eIdx + 1]
                            let sx2 = stemUp ? (ev2.nx + 4.8) : (ev2.nx - 4.8)
                            let beamY = stemUp ? Math.min(ny, ev2.ny) - 28 : Math.max(ny, ev2.ny) + 28
                            // Stem 1
                            ctx.beginPath(); ctx.moveTo(sx, ny); ctx.lineTo(sx, beamY); ctx.stroke()
                            // Stem 2
                            ctx.beginPath(); ctx.moveTo(sx2, ev2.ny); ctx.lineTo(sx2, beamY); ctx.stroke()
                            // Thick horizontal engraver beam
                            ctx.lineWidth = 3.4
                            ctx.beginPath(); ctx.moveTo(sx - 0.5, beamY); ctx.lineTo(sx2 + 0.5, beamY); ctx.stroke()
                            ctx.lineWidth = 1.25
                        } else if (!beamedWithPrev) {
                            ctx.beginPath(); ctx.moveTo(sx, ny); ctx.lineTo(sx, syEnd); ctx.stroke()
                            if (ev.span === 1) {
                                ctx.beginPath()
                                ctx.moveTo(sx, syEnd)
                                ctx.quadraticCurveTo(sx + 6, stemUp ? (syEnd + 5) : (syEnd - 5), sx + 6, stemUp ? (syEnd + 11) : (syEnd - 11))
                                ctx.stroke()
                            }
                        }
                    }
                }

                // Schenkerian Analysis Slurs
                if (root.showSchenker && backend.state.schenker) {
                    let dSlurs = backend.state.schenker.descantSlurs || []
                    for (let i = 0; i < dSlurs.length; ++i) {
                        let sl = dSlurs[i]
                        let x0 = leftX + sl.fromBeat * beatWidth + 8
                        let x1 = leftX + sl.toBeat * beatWidth + 8
                        let isUr = sl.kind === "urlinie"
                        let baseY = trebleTop - 14
                        let arcH = -(isUr ? 44 : 12 + sl.level * 7)
                        ctx.strokeStyle = isUr ? root.theme.schenkerPrimary : root.theme.schenkerDescant
                        ctx.lineWidth = isUr ? 1.8 : 1.05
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
                        let baseY = bassTop + 4 * lineGap + 18
                        let arcH = 12 + sl.level * 7
                        ctx.strokeStyle = (sl.kind === "td" || sl.kind === "dt") ? root.theme.schenkerPrimary : root.theme.schenkerBass
                        ctx.lineWidth = (sl.kind === "td" || sl.kind === "dt") ? 1.7 : 1.05
                        ctx.beginPath()
                        ctx.moveTo(x0, baseY)
                        ctx.quadraticCurveTo((x0 + x1) / 2, baseY + arcH, x1, baseY)
                        ctx.stroke()
                    }
                }

                // Playhead cursor
                if (backend.activeSlice >= 0) {
                    let px = leftX + backend.activeSlice * sliceW + 8
                    ctx.strokeStyle = root.theme.playheadColor
                    ctx.lineWidth = 2.0
                    ctx.beginPath()
                    ctx.moveTo(px, trebleTop - 48)
                    ctx.lineTo(px, bassTop + 4 * lineGap + 74)
                    ctx.stroke()
                }
            }

            // Classic Sequencer Matrix Roll (Light Parchment or Dark Slate Drafting Grid)
            function drawMatrixRoll(ctx) {
                let nBeats = root.beatCount()
                let gridW = width - keyStripWidth
                let topY = headerHeight
                let dark = root.theme.useDarkPaper
                let vc = root.theme.voiceColors

                // 1. Pitch rows + Piano Keyboard
                for (let m = maxMidi; m >= minMidi; --m) {
                    let y = topY + (maxMidi - m) * rowHeight
                    let black = isBlackKey(m)
                    let isC = ((m % 12) === 0)
                    let inSop = (m >= 60 && m <= 81)

                    if (dark) {
                        ctx.fillStyle = black
                            ? (inSop ? "#1c2026" : "#15181d")
                            : (inSop ? "#242931" : "#1d2128")
                    } else {
                        ctx.fillStyle = black
                            ? (inSop ? "#e6e2d8" : "#ddd9ce")
                            : (inSop ? "#fcfaf2" : "#f2eee4")
                    }
                    ctx.fillRect(keyStripWidth, y, gridW, rowHeight)

                    // Hover pitch row tint in Soprano band
                    if (m === root.hoverMidi && inSop) {
                        ctx.fillStyle = dark ? "rgba(116, 180, 238, 0.14)" : "rgba(0, 60, 140, 0.08)"
                        ctx.fillRect(keyStripWidth, y, gridW, rowHeight)
                    }

                    ctx.strokeStyle = isC ? (dark ? "#464e58" : "#888888") : (dark ? "#2a3038" : "#d0ccc0")
                    ctx.lineWidth = isC ? 1.2 : 0.7
                    ctx.beginPath()
                    ctx.moveTo(keyStripWidth, y + rowHeight)
                    ctx.lineTo(width, y + rowHeight)
                    ctx.stroke()

                    // Tactile Piano Key
                    ctx.fillStyle = black ? "#202226" : "#f8f7f2"
                    ctx.fillRect(0, y, keyStripWidth - 2, rowHeight)
                    ctx.strokeStyle = "#666666"
                    ctx.lineWidth = 0.7
                    ctx.strokeRect(0, y, keyStripWidth - 2, rowHeight)

                    if (isC || m === 69) {
                        ctx.fillStyle = (m === 60) ? "#aa1111" : "#111111"
                        ctx.font = "bold 9px monospace"
                        ctx.fillText(midiLabel(m), 5, y + rowHeight - 3)
                    }
                }

                // Soprano editable zone line (C4)
                let c4Y = topY + (maxMidi - 60 + 1) * rowHeight
                ctx.strokeStyle = root.theme.schenkerPrimary
                ctx.setLineDash([4, 3])
                ctx.beginPath()
                ctx.moveTo(keyStripWidth, c4Y)
                ctx.lineTo(width, c4Y)
                ctx.stroke()
                ctx.setLineDash([])

                // 2. Beat columns, barlines, Roman numerals
                let anacrusis = backend.state.anacrusis === true
                let skel = backend.state.skeleton || []
                let inputBeats = backend.state.inputBeats || []

                for (let b = 0; b < nBeats; ++b) {
                    let x = keyStripWidth + b * beatWidth

                    if (b === backend.selectedBeat) {
                        ctx.fillStyle = dark ? "rgba(116, 180, 238, 0.10)" : "rgba(0, 60, 140, 0.08)"
                        ctx.fillRect(x, 0, beatWidth, height)
                    }

                    let isBar = anacrusis ? (b === 1 || (b > 1 && (b - 1) % 4 === 0)) : (b % 4 === 0)
                    ctx.strokeStyle = isBar ? (dark ? "#586270" : "#444444") : (dark ? "#2e3540" : "#b8b4a8")
                    ctx.lineWidth = isBar ? 1.4 : 0.8
                    ctx.beginPath()
                    ctx.moveTo(x, topY)
                    ctx.lineTo(x, topY + totalSemis * rowHeight)
                    ctx.stroke()

                    ctx.strokeStyle = dark ? "#22272f" : "#dcd8cc"
                    ctx.lineWidth = 0.6
                    ctx.beginPath()
                    ctx.moveTo(x + beatWidth / 2, topY)
                    ctx.lineTo(x + beatWidth / 2, topY + totalSemis * rowHeight)
                    ctx.stroke()

                    ctx.fillStyle = (b === backend.selectedBeat) ? root.theme.accentText : root.theme.scoreSubInk
                    ctx.font = "bold 10px monospace"
                    ctx.fillText("" + (b + 1), x + 5, 16)

                    if (inputBeats[b] && inputBeats[b].fermata) {
                        ctx.fillStyle = root.theme.schenkerPrimary
                        ctx.font = "bold 10px monospace"
                        ctx.fillText("[F]", x + beatWidth - 24, 16)
                    }

                    let footY = topY + totalSemis * rowHeight + 16
                    if (skel[b]) {
                        ctx.fillStyle = skel[b].fermata ? root.theme.schenkerPrimary : root.theme.scoreInk
                        ctx.font = (skel[b].fermata ? "bold " : "") + "11px serif"
                        ctx.fillText(skel[b].roman, x + 4, footY)
                        ctx.fillStyle = root.theme.scoreSubInk
                        ctx.font = "9px monospace"
                        ctx.fillText("s=" + skel[b].score, x + 4, footY + 13)
                    }
                }

                // 3. Note blocks
                let slices = backend.state.slices || []
                let sliceW = beatWidth / 2
                for (let v = 0; v < 4; ++v) {
                    let col = vc[v]
                    let s = 0
                    while (s < slices.length) {
                        let sl = slices[s]
                        let midi = sl.pitches[v]
                        let orn = sl.ornaments[v]
                        let span = 1
                        while (s + span < slices.length && !slices[s + span].struck[v] && slices[s + span].pitches[v] === midi) {
                            span++
                        }

                        let x = keyStripWidth + s * sliceW + 1
                        let w = Math.max(6, span * sliceW - 2)
                        let y = topY + (maxMidi - midi) * rowHeight + 1
                        let h = rowHeight - 2

                        let isOrn = (orn !== "skeletal" && v < 3)
                        ctx.fillStyle = isOrn ? root.theme.matrixPaper : col
                        ctx.fillRect(x, y, w, h)
                        ctx.strokeStyle = col
                        ctx.lineWidth = isOrn ? 1.8 : 1.0
                        ctx.strokeRect(x, y, w, h)

                        if (w >= 26) {
                            ctx.fillStyle = isOrn ? col : (dark && v === 3 ? "#111111" : "#ffffff")
                            ctx.font = "bold 9px monospace"
                            ctx.fillText(sl.names[v], x + 3, y + h - 2)
                        }

                        s += span
                    }
                }

                // 4. Schenkerian arcs
                if (root.showSchenker && backend.state.schenker) {
                    drawMatrixSlurs(ctx, backend.state.schenker.descantSlurs || [], 38, -1, root.theme.schenkerDescant)
                    drawMatrixSlurs(ctx, backend.state.schenker.bassSlurs || [], topY + totalSemis * rowHeight + 42, 1, root.theme.schenkerBass)
                }

                // 5. Playhead
                if (backend.activeSlice >= 0) {
                    let px = keyStripWidth + backend.activeSlice * sliceW + sliceW * 0.5
                    ctx.strokeStyle = root.theme.playheadColor
                    ctx.lineWidth = 2.0
                    ctx.beginPath()
                    ctx.moveTo(px, 0)
                    ctx.lineTo(px, height)
                    ctx.stroke()
                }
            }

            function drawMatrixSlurs(ctx, slurs, baseY, dir, color) {
                for (let i = 0; i < slurs.length; ++i) {
                    let sl = slurs[i]
                    let x0 = keyStripWidth + sl.fromBeat * beatWidth + beatWidth * 0.3
                    let x1 = keyStripWidth + sl.toBeat * beatWidth + beatWidth * 0.3
                    let isUr = sl.kind === "urlinie"
                    let arcH = (isUr ? 18 : 7 + sl.level * 4) * dir
                    ctx.strokeStyle = isUr ? root.theme.schenkerPrimary : color
                    ctx.lineWidth = isUr ? 1.8 : 1.05
                    ctx.beginPath()
                    ctx.moveTo(x0, baseY)
                    ctx.quadraticCurveTo((x0 + x1) / 2, baseY + arcH, x1, baseY)
                    ctx.stroke()
                }
            }

            MouseArea {
                anchors.fill: parent
                hoverEnabled: true
                acceptedButtons: Qt.LeftButton | Qt.RightButton

                onPositionChanged: (mouse) => {
                    let nBeats = root.beatCount()
                    let originX = root.staffMode ? 96 : keyStripWidth
                    let b = Math.floor((mouse.x - originX) / beatWidth)
                    if (b < 0 || b >= nBeats) {
                        root.hoverBeat = -1; root.hoverMidi = -1; root.hoverInfo = ""
                        return
                    }
                    root.hoverBeat = b
                    if (!root.staffMode && mouse.y >= headerHeight && mouse.y <= headerHeight + totalSemis * rowHeight) {
                        let m = maxMidi - Math.floor((mouse.y - headerHeight) / rowHeight)
                        if (m !== root.hoverMidi) {
                            root.hoverMidi = m
                            canvas.requestPaint()
                        }
                        let editable = (m >= 60 && m <= 81) ? " (click to set Soprano)" : ""
                        root.hoverInfo = "Beat #" + (b + 1) + " · Pitch " + midiLabel(m) + editable
                    } else {
                        let skel = backend.state.skeleton
                        let ch = (skel && skel[b]) ? skel[b].roman : ""
                        root.hoverInfo = "Beat #" + (b + 1) + (ch ? (" · Chord " + ch) : "") + " (click to inspect · R-click: fermata)"
                    }
                }

                onExited: {
                    root.hoverBeat = -1
                    root.hoverMidi = -1
                    root.hoverInfo = ""
                    if (!root.staffMode) canvas.requestPaint()
                }

                onClicked: (mouse) => {
                    let nBeats = root.beatCount()
                    if (nBeats <= 0) return

                    let originX = root.staffMode ? 96 : keyStripWidth
                    let beatIdx = Math.floor((mouse.x - originX) / beatWidth)
                    if (beatIdx < 0 || beatIdx >= nBeats) return

                    backend.selectedBeat = beatIdx

                    if (mouse.button === Qt.RightButton) {
                        backend.toggleBeatFermata(beatIdx)
                        return
                    }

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
