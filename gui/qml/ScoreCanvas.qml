import QtQuick
import QtQuick.Controls

// Sunken 3D viewport frame containing the Engraved Grand Staff / Matrix Roll
Rectangle {
    id: root
    color: "#fbf8ef"

    property bool staffMode: true
    property bool showSchenker: true
    property bool showOrnaments: true

    readonly property int minMidi: 38   // D2
    readonly property int maxMidi: 82   // Bb5
    readonly property int totalSemis: maxMidi - minMidi + 1
    readonly property int rowHeight: 14
    readonly property int keyStripWidth: 54
    readonly property int beatWidth: 66
    readonly property int headerHeight: 46
    readonly property int footerHeight: 56

    // Classic drafting / engraver ink palette: Bass=burgundy, Tenor=forest, Alto=navy, Soprano=black
    readonly property var voiceColors: ["#7a1212", "#0b5d1e", "#003388", "#111111"]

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

    Connections {
        target: backend
        function onStateChanged() { canvas.requestPaint() }
        function onActiveSliceChanged() { canvas.requestPaint() }
        function onSelectedBeatChanged() { canvas.requestPaint() }
    }
    onStaffModeChanged: canvas.requestPaint()
    onShowSchenkerChanged: canvas.requestPaint()
    onShowOrnamentsChanged: canvas.requestPaint()

    // Classic 2px sunken 3D bevel around the viewport
    Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: "#404040"; z: 10 }
    Rectangle { anchors.top: parent.top; anchors.left: parent.left; anchors.bottom: parent.bottom; width: 1; color: "#404040"; z: 10 }
    Rectangle { anchors.top: parent.top; anchors.topMargin: 1; anchors.left: parent.left; anchors.leftMargin: 1; anchors.right: parent.right; anchors.rightMargin: 1; height: 1; color: "#808080"; z: 10 }
    Rectangle { anchors.top: parent.top; anchors.topMargin: 1; anchors.left: parent.left; anchors.leftMargin: 1; anchors.bottom: parent.bottom; anchors.bottomMargin: 1; width: 1; color: "#808080"; z: 10 }
    Rectangle { anchors.bottom: parent.bottom; anchors.left: parent.left; anchors.right: parent.right; height: 1; color: "#ffffff"; z: 10 }
    Rectangle { anchors.top: parent.top; anchors.right: parent.right; anchors.bottom: parent.bottom; width: 1; color: "#ffffff"; z: 10 }

    Flickable {
        id: flick
        anchors.fill: parent
        anchors.margins: 2
        clip: true
        contentWidth: Math.max(width, keyStripWidth + beatCount() * beatWidth + 80)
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
                ctx.fillStyle = root.staffMode ? "#fbf8ef" : "#f4f2eb"
                ctx.fillRect(0, 0, width, height)

                if (root.staffMode) {
                    drawGrandStaff(ctx)
                } else {
                    drawMatrixRoll(ctx)
                }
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
                let trebleTop = 148
                let lineGap = 13
                let bassTop = trebleTop + 140
                let leftX = 86

                // Engraved title header on parchment paper
                ctx.fillStyle = "#111111"
                ctx.font = "bold 17px serif"
                ctx.fillText(backend.state.title || "Chorale", 28, 34)
                ctx.fillStyle = "#444444"
                ctx.font = "italic 11px serif"
                let keyLbl = (backend.state.isMinor ? "A minor" : "C major") +
                    "  —  Harmonized by CHORUST (after K. Ebcioğlu's CHORAL, RC 12628)"
                ctx.fillText(keyLbl, 28, 52)

                // Voice ink legend top-right
                let legend = [
                    { t: "Soprano", c: voiceColors[3] },
                    { t: "Alto", c: voiceColors[2] },
                    { t: "Tenor", c: voiceColors[1] },
                    { t: "Bass", c: voiceColors[0] }
                ]
                for (let k = 0; k < 4; ++k) {
                    let lx = 28 + k * 76
                    ctx.fillStyle = legend[k].c
                    ctx.fillRect(lx, 62, 10, 8)
                    ctx.fillStyle = "#222222"
                    ctx.font = "10px sans-serif"
                    ctx.fillText(legend[k].t, lx + 14, 70)
                }

                // Grand staff left bracket bar
                let rightX = Math.max(width - 28, leftX + nBeats * beatWidth + 20)
                ctx.strokeStyle = "#111111"
                ctx.lineWidth = 2.0
                ctx.beginPath()
                ctx.moveTo(26, trebleTop)
                ctx.lineTo(26, bassTop + 4 * lineGap)
                ctx.stroke()

                // Staff lines (5 treble, 5 bass)
                ctx.strokeStyle = "#2a2a2a"
                ctx.lineWidth = 1.0
                for (let l = 0; l < 5; ++l) {
                    let ty = trebleTop + l * lineGap
                    let by = bassTop + l * lineGap
                    ctx.beginPath(); ctx.moveTo(26, ty); ctx.lineTo(rightX, ty); ctx.stroke()
                    ctx.beginPath(); ctx.moveTo(26, by); ctx.lineTo(rightX, by); ctx.stroke()
                }

                // Double barline at end
                ctx.lineWidth = 1.0
                ctx.beginPath(); ctx.moveTo(rightX - 5, trebleTop); ctx.lineTo(rightX - 5, bassTop + 4 * lineGap); ctx.stroke()
                ctx.lineWidth = 3.0
                ctx.beginPath(); ctx.moveTo(rightX, trebleTop); ctx.lineTo(rightX, bassTop + 4 * lineGap); ctx.stroke()

                // Classic Treble & Bass clef marks + Time Signature C
                ctx.fillStyle = "#111111"
                ctx.font = "bold 28px serif"
                ctx.fillText("G", 32, trebleTop + 3.4 * lineGap)
                ctx.fillText("F", 34, bassTop + 2.5 * lineGap)
                ctx.font = "bold 20px serif"
                ctx.fillText("C", 58, trebleTop + 2.6 * lineGap)
                ctx.fillText("C", 58, bassTop + 2.6 * lineGap)

                let skel = backend.state.skeleton || []
                let slices = backend.state.slices || []
                let anacrusis = backend.state.anacrusis === true
                let sliceW = beatWidth / 2

                function yForVoiceMidi(v, midi) {
                    let d = midiToDiatonicStep(midi)
                    if (v >= 2) {
                        // Treble top line F5 = diatonic 38
                        return trebleTop + (38 - d) * (lineGap / 2)
                    } else {
                        // Bass top line A3 = diatonic 26
                        return bassTop + (26 - d) * (lineGap / 2)
                    }
                }

                // Beat columns, barlines, fermatas, and Roman numeral analysis
                for (let b = 0; b < nBeats; ++b) {
                    let x = leftX + b * beatWidth

                    if (b === backend.selectedBeat) {
                        ctx.fillStyle = "rgba(0, 0, 128, 0.08)"
                        ctx.fillRect(x - 10, trebleTop - 55, beatWidth, (bassTop + 4 * lineGap) - trebleTop + 140)
                    }

                    let isBar = anacrusis ? (b === 1 || (b > 1 && (b - 1) % 4 === 0)) : (b % 4 === 0)
                    if (isBar && b > 0) {
                        ctx.strokeStyle = "#222222"
                        ctx.lineWidth = 1.1
                        ctx.beginPath()
                        ctx.moveTo(x - 14, trebleTop)
                        ctx.lineTo(x - 14, bassTop + 4 * lineGap)
                        ctx.stroke()
                    }

                    // Beat number faintly above
                    ctx.fillStyle = (b === backend.selectedBeat) ? "#000080" : "#777777"
                    ctx.font = "9px monospace"
                    ctx.fillText("" + (b + 1), x + 4, trebleTop - 42)

                    if (skel[b]) {
                        // Fermata above treble staff
                        if (skel[b].fermata) {
                            ctx.strokeStyle = "#111111"
                            ctx.lineWidth = 1.4
                            ctx.beginPath()
                            ctx.arc(x + 8, trebleTop - 22, 8, Math.PI, 0, false)
                            ctx.stroke()
                            ctx.fillStyle = "#111111"
                            ctx.beginPath()
                            ctx.arc(x + 8, trebleTop - 23, 1.8, 0, Math.PI * 2)
                            ctx.fill()
                        }

                        // Roman numeral analysis below bass staff (classic academic serif)
                        ctx.fillStyle = skel[b].fermata ? "#7a1212" : "#111111"
                        ctx.font = (skel[b].fermata ? "bold " : "") + "12px serif"
                        ctx.fillText(skel[b].roman, x - 4, bassTop + 4 * lineGap + 64)
                    }
                }

                // Draw engraved SATB notes
                for (let v = 0; v < 4; ++v) {
                    let col = voiceColors[v]
                    let stemUp = (v === 3 || v === 1)
                    let s = 0
                    while (s < slices.length) {
                        let sl = slices[s]
                        let midi = sl.pitches[v]
                        let orn = sl.ornaments[v]
                        let span = 1
                        while (s + span < slices.length && !slices[s + span].struck[v] && slices[s + span].pitches[v] === midi) {
                            span++
                        }

                        let nx = leftX + s * sliceW + 8
                        let ny = yForVoiceMidi(v, midi)
                        let d = midiToDiatonicStep(midi)

                        // Ledger lines
                        ctx.strokeStyle = "#222222"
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
                        let nm = sl.names[v]
                        if (nm.indexOf("#") >= 0) {
                            ctx.fillStyle = col; ctx.font = "bold 12px serif"
                            ctx.fillText("♯", nx - 15, ny + 4)
                        } else if (nm.indexOf("b") >= 0) {
                            ctx.fillStyle = col; ctx.font = "bold 12px serif"
                            ctx.fillText("♭", nx - 15, ny + 4)
                        }

                        // Notehead (classic tilted oval)
                        ctx.fillStyle = col
                        ctx.beginPath()
                        ctx.ellipse(nx, ny, 5.2, 3.8, -0.32, 0, Math.PI * 2)
                        ctx.fill()

                        // Subtle square box around fill-in ornaments if enabled
                        if (root.showOrnaments && v < 3 && orn !== "skeletal") {
                            ctx.strokeStyle = "#886600"
                            ctx.lineWidth = 0.9
                            ctx.strokeRect(nx - 7, ny - 6, 14, 12)
                        }

                        // Stem
                        ctx.strokeStyle = col
                        ctx.lineWidth = 1.25
                        let sx = stemUp ? (nx + 4.8) : (nx - 4.8)
                        let syEnd = stemUp ? (ny - 28) : (ny + 28)
                        ctx.beginPath()
                        ctx.moveTo(sx, ny)
                        ctx.lineTo(sx, syEnd)
                        ctx.stroke()

                        // Eighth-note flag
                        if (span === 1) {
                            ctx.beginPath()
                            ctx.moveTo(sx, syEnd)
                            ctx.quadraticCurveTo(sx + 6, stemUp ? (syEnd + 5) : (syEnd - 5), sx + 6, stemUp ? (syEnd + 11) : (syEnd - 11))
                            ctx.stroke()
                        }

                        s += span
                    }
                }

                // Schenkerian Analysis Slurs (Ebcioğlu RC12628 §2.2.2)
                if (root.showSchenker && backend.state.schenker) {
                    let dSlurs = backend.state.schenker.descantSlurs || []
                    for (let i = 0; i < dSlurs.length; ++i) {
                        let sl = dSlurs[i]
                        let x0 = leftX + sl.fromBeat * beatWidth + 8
                        let x1 = leftX + sl.toBeat * beatWidth + 8
                        let isUr = sl.kind === "urlinie"
                        let baseY = trebleTop - 14
                        let arcH = -(isUr ? 44 : 12 + sl.level * 7)
                        ctx.strokeStyle = isUr ? "#990000" : "#003388"
                        ctx.lineWidth = isUr ? 1.8 : 1.0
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
                        ctx.strokeStyle = (sl.kind === "td" || sl.kind === "dt") ? "#990000" : "#553311"
                        ctx.lineWidth = (sl.kind === "td" || sl.kind === "dt") ? 1.7 : 1.0
                        ctx.beginPath()
                        ctx.moveTo(x0, baseY)
                        ctx.quadraticCurveTo((x0 + x1) / 2, baseY + arcH, x1, baseY)
                        ctx.stroke()
                    }
                }

                // Playhead cursor
                if (backend.activeSlice >= 0) {
                    let px = leftX + backend.activeSlice * sliceW + 8
                    ctx.strokeStyle = "#cc0000"
                    ctx.lineWidth = 2.0
                    ctx.beginPath()
                    ctx.moveTo(px, trebleTop - 48)
                    ctx.lineTo(px, bassTop + 4 * lineGap + 74)
                    ctx.stroke()
                }
            }

            // Classic 1980s Sequencer / Matrix Piano Roll (Light ivory paper + drafting ink blocks)
            function drawMatrixRoll(ctx) {
                let nBeats = root.beatCount()
                let gridW = width - keyStripWidth
                let topY = headerHeight

                // 1. Pitch rows + classic ivory/ebony piano keys
                for (let m = maxMidi; m >= minMidi; --m) {
                    let y = topY + (maxMidi - m) * rowHeight
                    let black = isBlackKey(m)
                    let isC = ((m % 12) === 0)
                    let inSopranoBand = (m >= 60 && m <= 81)

                    if (black) {
                        ctx.fillStyle = inSopranoBand ? "#e7e4da" : "#dedbd1"
                    } else {
                        ctx.fillStyle = inSopranoBand ? "#fcfaf2" : "#f2efe5"
                    }
                    ctx.fillRect(keyStripWidth, y, gridW, rowHeight)

                    ctx.strokeStyle = isC ? "#888888" : "#d0cdc2"
                    ctx.lineWidth = isC ? 1.2 : 0.7
                    ctx.beginPath()
                    ctx.moveTo(keyStripWidth, y + rowHeight)
                    ctx.lineTo(width, y + rowHeight)
                    ctx.stroke()

                    // Piano key
                    ctx.fillStyle = black ? "#222222" : "#ffffff"
                    ctx.fillRect(0, y, keyStripWidth - 2, rowHeight)
                    ctx.strokeStyle = "#777777"
                    ctx.lineWidth = 0.7
                    ctx.strokeRect(0, y, keyStripWidth - 2, rowHeight)

                    if (isC || m === 69) {
                        ctx.fillStyle = (m === 60) ? "#990000" : "#111111"
                        ctx.font = "bold 9px monospace"
                        ctx.fillText(midiLabel(m), 5, y + rowHeight - 3)
                    }
                }

                // Soprano editable boundary line at C4
                let c4Y = topY + (maxMidi - 60 + 1) * rowHeight
                ctx.strokeStyle = "#990000"
                ctx.setLineDash([4, 3])
                ctx.beginPath()
                ctx.moveTo(keyStripWidth, c4Y)
                ctx.lineTo(width, c4Y)
                ctx.stroke()
                ctx.setLineDash([])

                // 2. Beat grid, barlines, headers, Roman numerals
                let anacrusis = backend.state.anacrusis === true
                let skel = backend.state.skeleton || []
                let inputBeats = backend.state.inputBeats || []

                for (let b = 0; b < nBeats; ++b) {
                    let x = keyStripWidth + b * beatWidth

                    if (b === backend.selectedBeat) {
                        ctx.fillStyle = "rgba(0, 0, 128, 0.09)"
                        ctx.fillRect(x, 0, beatWidth, height)
                    }

                    let isBar = anacrusis ? (b === 1 || (b > 1 && (b - 1) % 4 === 0)) : (b % 4 === 0)
                    ctx.strokeStyle = isBar ? "#444444" : "#b8b4a8"
                    ctx.lineWidth = isBar ? 1.4 : 0.8
                    ctx.beginPath()
                    ctx.moveTo(x, topY)
                    ctx.lineTo(x, topY + totalSemis * rowHeight)
                    ctx.stroke()

                    // Mid-beat eighth grid line
                    ctx.strokeStyle = "#dcd8cc"
                    ctx.lineWidth = 0.6
                    ctx.beginPath()
                    ctx.moveTo(x + beatWidth / 2, topY)
                    ctx.lineTo(x + beatWidth / 2, topY + totalSemis * rowHeight)
                    ctx.stroke()

                    // Beat number
                    ctx.fillStyle = (b === backend.selectedBeat) ? "#000080" : "#333333"
                    ctx.font = "bold 10px monospace"
                    ctx.fillText("" + (b + 1), x + 5, 16)

                    if (inputBeats[b] && inputBeats[b].fermata) {
                        ctx.fillStyle = "#990000"
                        ctx.font = "bold 11px monospace"
                        ctx.fillText("[F]", x + beatWidth - 24, 16)
                    }

                    let footY = topY + totalSemis * rowHeight + 16
                    if (skel[b]) {
                        ctx.fillStyle = skel[b].fermata ? "#7a1212" : "#111111"
                        ctx.font = (skel[b].fermata ? "bold " : "") + "11px serif"
                        ctx.fillText(skel[b].roman, x + 4, footY)
                        ctx.fillStyle = "#666666"
                        ctx.font = "9px monospace"
                        ctx.fillText("s=" + skel[b].score, x + 4, footY + 13)
                    }
                }

                // 3. Solid rectangular note blocks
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

                        let x = keyStripWidth + s * sliceW + 1
                        let w = Math.max(6, span * sliceW - 2)
                        let y = topY + (maxMidi - midi) * rowHeight + 1
                        let h = rowHeight - 2

                        let isOrn = (orn !== "skeletal" && v < 3)
                        ctx.fillStyle = isOrn ? "#ffffff" : col
                        ctx.fillRect(x, y, w, h)
                        ctx.strokeStyle = col
                        ctx.lineWidth = isOrn ? 1.8 : 1.0
                        ctx.strokeRect(x, y, w, h)

                        if (w >= 26) {
                            ctx.fillStyle = isOrn ? col : "#ffffff"
                            ctx.font = "bold 9px monospace"
                            ctx.fillText(sl.names[v], x + 3, y + h - 2)
                        }

                        s += span
                    }
                }

                // 4. Schenkerian arcs in header/footer
                if (root.showSchenker && backend.state.schenker) {
                    drawMatrixSlurs(ctx, backend.state.schenker.descantSlurs || [], 38, -1, "#003388")
                    drawMatrixSlurs(ctx, backend.state.schenker.bassSlurs || [], topY + totalSemis * rowHeight + 42, 1, "#7a1212")
                }

                // 5. Playhead
                if (backend.activeSlice >= 0) {
                    let px = keyStripWidth + backend.activeSlice * sliceW + sliceW * 0.5
                    ctx.strokeStyle = "#cc0000"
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
                    ctx.strokeStyle = isUr ? "#990000" : color
                    ctx.lineWidth = isUr ? 1.8 : 1.0
                    ctx.beginPath()
                    ctx.moveTo(x0, baseY)
                    ctx.quadraticCurveTo((x0 + x1) / 2, baseY + arcH, x1, baseY)
                    ctx.stroke()
                }
            }

            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                onClicked: (mouse) => {
                    let nBeats = root.beatCount()
                    if (nBeats <= 0) return

                    let originX = root.staffMode ? 86 : keyStripWidth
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
