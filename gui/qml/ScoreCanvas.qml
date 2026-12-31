import QtQuick
import QtQuick.Controls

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

    readonly property int minMidi: 38
    readonly property int maxMidi: 82
    readonly property int totalSemis: maxMidi - minMidi + 1
    readonly property int rowHeight: 14
    readonly property int keyStripWidth: 54
    readonly property int beatWidth: 66
    readonly property int headerHeight: 46
    readonly property int footerHeight: 54

    function beatCount() { return backend.state.inputBeats ? backend.state.inputBeats.length : 0 }
    function isBlackKey(m) { let p = ((m % 12) + 12) % 12; return p === 1 || p === 3 || p === 6 || p === 8 || p === 10 }
    function midiLabel(m) { const n = ["C","C#","D","Eb","E","F","F#","G","Ab","A","Bb","B"]; return n[((m % 12) + 12) % 12] + (Math.floor(m / 12) - 1) }

    function ensurePlayheadVisible() {
        if (backend.activeSlice < 0) return
        let px = (staffMode ? 94 : keyStripWidth) + backend.activeSlice * (beatWidth / 2)
        if (px < flick.contentX + 60 || px > flick.contentX + flick.width - 120)
            flick.contentX = Math.max(0, Math.min(px - flick.width * 0.28, flick.contentWidth - flick.width))
    }

    Connections {
        target: backend
        function onStateChanged() { canvas.requestPaint() }
        function onActiveSliceChanged() { ensurePlayheadVisible(); canvas.requestPaint() }
        function onSelectedBeatChanged() { canvas.requestPaint() }
    }
    Connections { target: root.theme; function onDarkPaperChanged() { canvas.requestPaint() } }
    onStaffModeChanged: canvas.requestPaint()
    onShowSchenkerChanged: canvas.requestPaint()
    onShowOrnamentsChanged: canvas.requestPaint()

    Rectangle { anchors.fill: parent; color: "transparent"; border.width: 2; border.color: theme.bevelDeep; z: 10 }

    Flickable {
        id: flick
        anchors { fill: parent; margins: 2 }
        clip: true
        contentWidth: Math.max(width, (staffMode ? 94 : keyStripWidth) + beatCount() * beatWidth + 80)
        contentHeight: Math.max(height, staffMode ? 590 : (headerHeight + totalSemis * rowHeight + footerHeight))
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.horizontal: ScrollBar { policy: ScrollBar.AlwaysOn }
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        onContentXChanged: canvas.requestPaint()
        onContentYChanged: canvas.requestPaint()
        onWidthChanged: canvas.requestPaint()
        onHeightChanged: canvas.requestPaint()

        // Viewport-sized Canvas (stays well under GPU 16384px texture cap even on 512-beat full songs!)
        Canvas {
            id: canvas
            x: flick.contentX
            y: flick.contentY
            width: Math.max(1, flick.width)
            height: Math.max(1, flick.height)

            onPaint: {
                let ctx = getContext("2d")
                ctx.reset()
                ctx.fillStyle = root.staffMode ? root.theme.scorePaper : root.theme.matrixPaper
                ctx.fillRect(0, 0, width, height)
                ctx.save()
                ctx.translate(-flick.contentX, -flick.contentY)
                if (root.staffMode) drawGrandStaff(ctx); else drawMatrixRoll(ctx)
                ctx.restore()
            }

            function midiToDiatonic(m) {
                const map = [0,0,1,2,2,3,3,4,5,5,6,6]
                return (Math.floor(m / 12) - 1) * 7 + map[((m % 12) + 12) % 12]
            }

            function drawClefsAndBrace(ctx, trebleTop, bassTop, lg, ink) {
                let botY = bassTop + 4 * lg, midY = (trebleTop + botY) * 0.5
                ctx.strokeStyle = ink; ctx.lineWidth = 2.0
                ctx.beginPath()
                ctx.moveTo(26, trebleTop); ctx.bezierCurveTo(16, trebleTop + 26, 25, midY - 16, 14, midY)
                ctx.bezierCurveTo(25, midY + 16, 16, botY - 26, 26, botY); ctx.stroke()
                ctx.beginPath(); ctx.moveTo(28, trebleTop); ctx.lineTo(28, botY); ctx.stroke()

                // Treble G-clef
                let x = 42, gL = trebleTop + 3 * lg
                ctx.lineWidth = 1.7; ctx.beginPath()
                ctx.moveTo(x - 3, trebleTop + 5.1 * lg); ctx.quadraticCurveTo(x + 4, trebleTop + 5.4 * lg, x + 3, trebleTop + 4.4 * lg)
                ctx.lineTo(x + 1, trebleTop - 1.1 * lg); ctx.bezierCurveTo(x + 9, trebleTop - 1.3 * lg, x + 11, trebleTop + 0.8 * lg, x - 4, trebleTop + 2.3 * lg)
                ctx.bezierCurveTo(x - 11, trebleTop + 3.2 * lg, x - 4, trebleTop + 4.3 * lg, x + 5, trebleTop + 3.8 * lg)
                ctx.bezierCurveTo(x + 11, trebleTop + 3.4 * lg, x + 9, trebleTop + 2.2 * lg, x + 2, gL - 3)
                ctx.bezierCurveTo(x - 4, gL - 2, x - 4, gL + 5, x + 2, gL + 4); ctx.stroke()

                // Bass F-clef
                let fL = bassTop + lg
                ctx.fillStyle = ink; ctx.lineWidth = 2.0
                ctx.beginPath(); ctx.arc(x - 2, fL, 3.2, 0, Math.PI * 2); ctx.fill()
                ctx.beginPath(); ctx.moveTo(x - 2, fL)
                ctx.bezierCurveTo(x - 2, bassTop - 2, x + 11, bassTop - 1, x + 10, bassTop + 1.4 * lg)
                ctx.bezierCurveTo(x + 9, bassTop + 2.8 * lg, x + 1, bassTop + 3.5 * lg, x - 5, bassTop + 3.9 * lg); ctx.stroke()
                ctx.beginPath(); ctx.arc(x + 14, fL - 4.5, 1.8, 0, Math.PI * 2); ctx.fill()
                ctx.beginPath(); ctx.arc(x + 14, fL + 4.5, 1.8, 0, Math.PI * 2); ctx.fill()

                ctx.font = "bold 20px serif"
                ctx.fillText("C", 66, trebleTop + 2.55 * lg)
                ctx.fillText("C", 66, bassTop + 2.55 * lg)
            }

            function drawGrandStaff(ctx) {
                let nBeats = root.beatCount(), trebleTop = 148, lg = 13, bassTop = trebleTop + 140, leftX = 94
                let vc = root.theme.voiceColors
                let vx0 = flick.contentX, vx1 = flick.contentX + width
                let rightX = Math.max(flick.contentWidth - 28, leftX + nBeats * beatWidth + 20)
                let b0 = Math.max(0, Math.floor((vx0 - leftX) / beatWidth) - 2)
                let b1 = Math.min(nBeats, Math.ceil((vx1 - leftX) / beatWidth) + 2)

                // Keep title & legend crisp at viewport left
                let hx = vx0 + 24
                ctx.fillStyle = root.theme.scoreInk; ctx.font = "bold 16px serif"
                ctx.fillText(backend.state.title || "Chorale", hx, 32)
                ctx.fillStyle = root.theme.scoreSubInk; ctx.font = "italic 11px serif"
                ctx.fillText("Key: " + (backend.state.key || "C") + "  ·  " + nBeats + " beats  —  CHORUST (after K. Ebcioğlu's CHORAL, RC 12628)", hx, 49)

                const vNames = ["Bass", "Tenor", "Alto", "Soprano"]
                for (let k = 0; k < 4; ++k) {
                    let v = 3 - k, lx = hx + k * 76
                    ctx.fillStyle = vc[v]; ctx.fillRect(lx, 59, 10, 8)
                    ctx.fillStyle = root.theme.scoreSubInk; ctx.font = "10px sans-serif"; ctx.fillText(vNames[v], lx + 14, 67)
                }

                if (vx0 < 120) drawClefsAndBrace(ctx, trebleTop, bassTop, lg, root.theme.scoreInk)

                let sx0 = Math.max(28, vx0 - 20), sx1 = Math.min(rightX, vx1 + 20)
                ctx.strokeStyle = root.theme.scoreStaff; ctx.lineWidth = 1.0
                for (let l = 0; l < 5; ++l) {
                    ctx.beginPath(); ctx.moveTo(sx0, trebleTop + l * lg); ctx.lineTo(sx1, trebleTop + l * lg); ctx.stroke()
                    ctx.beginPath(); ctx.moveTo(sx0, bassTop + l * lg); ctx.lineTo(sx1, bassTop + l * lg); ctx.stroke()
                }
                if (rightX >= vx0 - 20 && rightX <= vx1 + 20) {
                    ctx.strokeStyle = root.theme.scoreInk; ctx.lineWidth = 1.0
                    ctx.beginPath(); ctx.moveTo(rightX - 5, trebleTop); ctx.lineTo(rightX - 5, bassTop + 4 * lg); ctx.stroke()
                    ctx.lineWidth = 3.0; ctx.beginPath(); ctx.moveTo(rightX, trebleTop); ctx.lineTo(rightX, bassTop + 4 * lg); ctx.stroke()
                }

                let skel = backend.state.skeleton || [], slices = backend.state.slices || []
                let anacrusis = backend.state.anacrusis === true, sliceW = beatWidth / 2
                let yVoice = (v, m) => (v >= 2) ? trebleTop + (38 - midiToDiatonic(m)) * (lg / 2) : bassTop + (26 - midiToDiatonic(m)) * (lg / 2)

                for (let b = b0; b < b1; ++b) {
                    let x = leftX + b * beatWidth
                    if (b === backend.selectedBeat) {
                        ctx.fillStyle = root.theme.darkPaper ? "rgba(109,168,230,0.12)" : "rgba(0,60,140,0.08)"
                        ctx.fillRect(x - 10, trebleTop - 52, beatWidth, (bassTop + 4 * lg) - trebleTop + 132)
                    }
                    let isBar = anacrusis ? (b === 1 || (b > 1 && (b - 1) % 4 === 0)) : (b % 4 === 0)
                    if (isBar && b > 0) {
                        ctx.strokeStyle = root.theme.scoreStaff; ctx.lineWidth = 1.1
                        ctx.beginPath(); ctx.moveTo(x - 14, trebleTop); ctx.lineTo(x - 14, bassTop + 4 * lg); ctx.stroke()
                    }
                    ctx.fillStyle = (b === backend.selectedBeat) ? root.theme.accentText : root.theme.scoreSubInk
                    ctx.font = "9px monospace"; ctx.fillText("" + (b + 1), x + 4, trebleTop - 40)
                    if (skel[b]) {
                        if (skel[b].fermata) {
                            ctx.strokeStyle = root.theme.scoreInk; ctx.lineWidth = 1.4
                            ctx.beginPath(); ctx.arc(x + 8, trebleTop - 21, 7.5, Math.PI, 0, false); ctx.stroke()
                            ctx.fillStyle = root.theme.scoreInk; ctx.beginPath(); ctx.arc(x + 8, trebleTop - 22, 1.7, 0, Math.PI * 2); ctx.fill()
                        }
                        ctx.fillStyle = skel[b].fermata ? root.theme.schenkerPri : root.theme.scoreInk
                        ctx.font = (skel[b].fermata ? "bold " : "") + "12px serif"
                        ctx.fillText(skel[b].roman, x - 4, bassTop + 4 * lg + 62)
                    }
                }

                // SATB notes + ledger lines + beamed eighth-note pairs (culled to visible slice range)
                let sMin = Math.max(0, b0 * 2 - 4), sMax = Math.min(slices.length, b1 * 2 + 4)
                for (let v = 0; v < 4; ++v) {
                    let col = vc[v], up = (v === 3 || v === 1), evs = [], s = sMin
                    while (s > 0 && s < slices.length && !slices[s].struck[v] && slices[s].pitches[v] === slices[s - 1].pitches[v]) s--
                    while (s < sMax) {
                        let sl = slices[s], m = sl.pitches[v], sp = 1
                        while (s + sp < slices.length && !slices[s + sp].struck[v] && slices[s + sp].pitches[v] === m) sp++
                        evs.push({ slice: s, beat: sl.beat, span: sp, midi: m, name: sl.names[v], orn: sl.ornaments[v], nx: leftX + s * sliceW + 8, ny: yVoice(v, m) })
                        s += sp
                    }
                    for (let i = 0; i < evs.length; ++i) {
                        let ev = evs[i]
                        if (ev.nx < vx0 - 40 || ev.nx > vx1 + 40) continue
                        let d = midiToDiatonic(ev.midi)
                        ctx.strokeStyle = root.theme.scoreStaff; ctx.lineWidth = 1.0
                        if (v >= 2) {
                            for (let ld = 28; ld >= d; ld -= 2) { let ly = trebleTop + (38 - ld) * (lg / 2); ctx.beginPath(); ctx.moveTo(ev.nx - 9, ly); ctx.lineTo(ev.nx + 9, ly); ctx.stroke() }
                            for (let ld = 40; ld <= d; ld += 2) { let ly = trebleTop + (38 - ld) * (lg / 2); ctx.beginPath(); ctx.moveTo(ev.nx - 9, ly); ctx.lineTo(ev.nx + 9, ly); ctx.stroke() }
                        } else {
                            for (let ld = 28; ld <= d; ld += 2) { let ly = bassTop + (26 - ld) * (lg / 2); ctx.beginPath(); ctx.moveTo(ev.nx - 9, ly); ctx.lineTo(ev.nx + 9, ly); ctx.stroke() }
                            for (let ld = 16; ld >= d; ld -= 2) { let ly = bassTop + (26 - ld) * (lg / 2); ctx.beginPath(); ctx.moveTo(ev.nx - 9, ly); ctx.lineTo(ev.nx + 9, ly); ctx.stroke() }
                        }
                        if (ev.name.indexOf("#") >= 0) { ctx.fillStyle = col; ctx.font = "bold 12px serif"; ctx.fillText("♯", ev.nx - 15, ev.ny + 4) }
                        else if (ev.name.indexOf("b") >= 0) { ctx.fillStyle = col; ctx.font = "bold 12px serif"; ctx.fillText("♭", ev.nx - 15, ev.ny + 4) }

                        ctx.fillStyle = col; ctx.beginPath(); ctx.ellipse(ev.nx, ev.ny, 5.2, 3.8, -0.32, 0, Math.PI * 2); ctx.fill()
                        if (root.showOrnaments && v < 3 && ev.orn !== "skeletal") {
                            ctx.strokeStyle = root.theme.darkPaper ? "#e0b048" : "#996600"; ctx.lineWidth = 0.9; ctx.strokeRect(ev.nx - 7, ev.ny - 6, 14, 12)
                        }

                        let beamNext = ev.span === 1 && i + 1 < evs.length && evs[i + 1].span === 1 && evs[i + 1].beat === ev.beat && ev.slice % 2 === 0
                        let beamedPrev = ev.span === 1 && i > 0 && evs[i - 1].span === 1 && evs[i - 1].beat === ev.beat && evs[i - 1].slice % 2 === 0
                        ctx.strokeStyle = col; ctx.lineWidth = 1.25
                        let sx = up ? ev.nx + 4.8 : ev.nx - 4.8
                        if (beamNext) {
                            let e2 = evs[i + 1], sx2 = up ? e2.nx + 4.8 : e2.nx - 4.8
                            let bY = up ? Math.min(ev.ny, e2.ny) - 27 : Math.max(ev.ny, e2.ny) + 27
                            ctx.beginPath(); ctx.moveTo(sx, ev.ny); ctx.lineTo(sx, bY); ctx.stroke()
                            ctx.beginPath(); ctx.moveTo(sx2, e2.ny); ctx.lineTo(sx2, bY); ctx.stroke()
                            ctx.lineWidth = 3.2; ctx.beginPath(); ctx.moveTo(sx - 0.5, bY); ctx.lineTo(sx2 + 0.5, bY); ctx.stroke()
                        } else if (!beamedPrev) {
                            let syE = up ? ev.ny - 27 : ev.ny + 27
                            ctx.beginPath(); ctx.moveTo(sx, ev.ny); ctx.lineTo(sx, syE); ctx.stroke()
                            if (ev.span === 1) {
                                ctx.beginPath(); ctx.moveTo(sx, syE); ctx.quadraticCurveTo(sx + 6, up ? syE + 5 : syE - 5, sx + 6, up ? syE + 11 : syE - 11); ctx.stroke()
                            }
                        }
                    }
                }

                if (root.showSchenker && backend.state.schenker) {
                    drawSlurs(ctx, backend.state.schenker.descantSlurs || [], leftX, trebleTop - 14, -1, root.theme.schenkerDesc, vx0, vx1)
                    drawSlurs(ctx, backend.state.schenker.bassSlurs || [], leftX, bassTop + 4 * lg + 18, 1, root.theme.schenkerBass, vx0, vx1)
                }

                if (backend.activeSlice >= 0) {
                    let px = leftX + backend.activeSlice * sliceW + 8
                    if (px >= vx0 - 10 && px <= vx1 + 10) {
                        ctx.strokeStyle = root.theme.playheadColor; ctx.lineWidth = 2.0
                        ctx.beginPath(); ctx.moveTo(px, trebleTop - 46); ctx.lineTo(px, bassTop + 4 * lg + 72); ctx.stroke()
                    }
                }
            }

            function drawMatrixRoll(ctx) {
                let nBeats = root.beatCount(), topY = headerHeight, dark = root.theme.darkPaper, vc = root.theme.voiceColors
                let vx0 = flick.contentX, vx1 = flick.contentX + width, fullH = flick.contentHeight
                let gx0 = Math.max(keyStripWidth, vx0), gx1 = Math.min(flick.contentWidth, vx1)
                let b0 = Math.max(0, Math.floor((vx0 - keyStripWidth) / beatWidth) - 1)
                let b1 = Math.min(nBeats, Math.ceil((vx1 - keyStripWidth) / beatWidth) + 1)

                for (let m = maxMidi; m >= minMidi; --m) {
                    let y = topY + (maxMidi - m) * rowHeight, blk = isBlackKey(m), isC = (m % 12 === 0), inS = (m >= 60 && m <= 81)
                    ctx.fillStyle = dark ? (blk ? (inS ? "#1c2026" : "#15181d") : (inS ? "#242931" : "#1d2128"))
                                         : (blk ? (inS ? "#e6e2d8" : "#ddd9ce") : (inS ? "#fcfaf2" : "#f2eee4"))
                    ctx.fillRect(gx0, y, gx1 - gx0, rowHeight)
                    if (m === root.hoverMidi && inS) {
                        ctx.fillStyle = dark ? "rgba(116,180,238,0.14)" : "rgba(0,60,140,0.08)"
                        ctx.fillRect(gx0, y, gx1 - gx0, rowHeight)
                    }
                    ctx.strokeStyle = isC ? (dark ? "#464e58" : "#888888") : (dark ? "#2a3038" : "#d0ccc0")
                    ctx.lineWidth = isC ? 1.2 : 0.7
                    ctx.beginPath(); ctx.moveTo(gx0, y + rowHeight); ctx.lineTo(gx1, y + rowHeight); ctx.stroke()
                }

                let c4Y = topY + (maxMidi - 60 + 1) * rowHeight
                ctx.strokeStyle = root.theme.schenkerPri; ctx.setLineDash([4, 3])
                ctx.beginPath(); ctx.moveTo(gx0, c4Y); ctx.lineTo(gx1, c4Y); ctx.stroke(); ctx.setLineDash([])

                let anacrusis = backend.state.anacrusis === true, skel = backend.state.skeleton || [], inp = backend.state.inputBeats || []
                for (let b = b0; b < b1; ++b) {
                    let x = keyStripWidth + b * beatWidth
                    if (b === backend.selectedBeat) { ctx.fillStyle = dark ? "rgba(116,180,238,0.10)" : "rgba(0,60,140,0.08)"; ctx.fillRect(x, 0, beatWidth, fullH) }
                    let isBar = anacrusis ? (b === 1 || (b > 1 && (b - 1) % 4 === 0)) : (b % 4 === 0)
                    ctx.strokeStyle = isBar ? (dark ? "#586270" : "#444444") : (dark ? "#2e3540" : "#b8b4a8")
                    ctx.lineWidth = isBar ? 1.4 : 0.8
                    ctx.beginPath(); ctx.moveTo(x, topY); ctx.lineTo(x, topY + totalSemis * rowHeight); ctx.stroke()

                    ctx.fillStyle = b === backend.selectedBeat ? root.theme.accentText : root.theme.scoreSubInk
                    ctx.font = "bold 10px monospace"; ctx.fillText("" + (b + 1), x + 5, 16)
                    if (inp[b] && inp[b].fermata) { ctx.fillStyle = root.theme.schenkerPri; ctx.fillText("[F]", x + beatWidth - 24, 16) }

                    let footY = topY + totalSemis * rowHeight + 16
                    if (skel[b]) {
                        ctx.fillStyle = skel[b].fermata ? root.theme.schenkerPri : root.theme.scoreInk
                        ctx.font = (skel[b].fermata ? "bold " : "") + "11px serif"; ctx.fillText(skel[b].roman, x + 4, footY)
                        ctx.fillStyle = root.theme.scoreSubInk; ctx.font = "9px monospace"; ctx.fillText("s=" + skel[b].score, x + 4, footY + 13)
                    }
                }

                let slices = backend.state.slices || [], sliceW = beatWidth / 2
                let sMin = Math.max(0, b0 * 2 - 4), sMax = Math.min(slices.length, b1 * 2 + 4)
                for (let v = 0; v < 4; ++v) {
                    let col = vc[v], s = sMin
                    while (s > 0 && s < slices.length && !slices[s].struck[v] && slices[s].pitches[v] === slices[s - 1].pitches[v]) s--
                    while (s < sMax) {
                        let sl = slices[s], m = sl.pitches[v], orn = sl.ornaments[v], sp = 1
                        while (s + sp < slices.length && !slices[s + sp].struck[v] && slices[s + sp].pitches[v] === m) sp++
                        let x = keyStripWidth + s * sliceW + 1, w = Math.max(6, sp * sliceW - 2), y = topY + (maxMidi - m) * rowHeight + 1, h = rowHeight - 2
                        let isOrn = orn !== "skeletal" && v < 3
                        ctx.fillStyle = isOrn ? root.theme.matrixPaper : col; ctx.fillRect(x, y, w, h)
                        ctx.strokeStyle = col; ctx.lineWidth = isOrn ? 1.8 : 1.0; ctx.strokeRect(x, y, w, h)
                        if (w >= 26) { ctx.fillStyle = isOrn ? col : (dark && v === 3 ? "#111111" : "#ffffff"); ctx.font = "bold 9px monospace"; ctx.fillText(sl.names[v], x + 3, y + h - 2) }
                        s += sp
                    }
                }

                if (root.showSchenker && backend.state.schenker) {
                    drawSlurs(ctx, backend.state.schenker.descantSlurs || [], keyStripWidth + 12, 36, -1, root.theme.schenkerDesc, vx0, vx1)
                    drawSlurs(ctx, backend.state.schenker.bassSlurs || [], keyStripWidth + 12, topY + totalSemis * rowHeight + 40, 1, root.theme.schenkerBass, vx0, vx1)
                }
                if (backend.activeSlice >= 0) {
                    let px = keyStripWidth + backend.activeSlice * sliceW + sliceW * 0.5
                    ctx.strokeStyle = root.theme.playheadColor; ctx.lineWidth = 2.0
                    ctx.beginPath(); ctx.moveTo(px, 0); ctx.lineTo(px, fullH); ctx.stroke()
                }

                // Sticky piano keyboard strip at viewport left
                for (let m = maxMidi; m >= minMidi; --m) {
                    let y = topY + (maxMidi - m) * rowHeight, blk = isBlackKey(m), isC = (m % 12 === 0)
                    ctx.fillStyle = blk ? "#202226" : "#f8f7f2"; ctx.fillRect(vx0, y, keyStripWidth - 2, rowHeight)
                    ctx.strokeStyle = "#666666"; ctx.lineWidth = 0.7; ctx.strokeRect(vx0, y, keyStripWidth - 2, rowHeight)
                    if (isC || m === 69) { ctx.fillStyle = m === 60 ? "#aa1111" : "#111111"; ctx.font = "bold 9px monospace"; ctx.fillText(midiLabel(m), vx0 + 5, y + rowHeight - 3) }
                }
            }

            function drawSlurs(ctx, slurs, ox, baseY, dir, color, vx0, vx1) {
                for (let i = 0; i < slurs.length; ++i) {
                    let sl = slurs[i], x0 = ox + sl.fromBeat * beatWidth + 8, x1 = ox + sl.toBeat * beatWidth + 8
                    if (x1 < vx0 - 20 || x0 > vx1 + 20) continue
                    let isUr = sl.kind === "urlinie", isTd = sl.kind === "td" || sl.kind === "dt"
                    let arcH = (isUr ? 40 : 10 + sl.level * 6) * dir
                    ctx.strokeStyle = (isUr || isTd) ? root.theme.schenkerPri : color
                    ctx.lineWidth = (isUr || isTd) ? 1.7 : 1.0
                    ctx.beginPath(); ctx.moveTo(x0, baseY); ctx.quadraticCurveTo((x0 + x1) / 2, baseY + arcH, x1, baseY); ctx.stroke()
                }
            }

            MouseArea {
                anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.LeftButton | Qt.RightButton
                onPositionChanged: (mouse) => {
                    let wx = mouse.x + flick.contentX, wy = mouse.y + flick.contentY
                    let nB = root.beatCount(), ox = root.staffMode ? 94 : keyStripWidth, b = Math.floor((wx - ox) / beatWidth)
                    if (b < 0 || b >= nB) { root.hoverBeat = -1; root.hoverMidi = -1; root.hoverInfo = ""; return }
                    root.hoverBeat = b
                    if (!root.staffMode && wy >= headerHeight && wy <= headerHeight + totalSemis * rowHeight) {
                        let m = maxMidi - Math.floor((wy - headerHeight) / rowHeight)
                        if (m !== root.hoverMidi) { root.hoverMidi = m; canvas.requestPaint() }
                        root.hoverInfo = "Beat #" + (b + 1) + " · " + midiLabel(m) + (m >= 60 && m <= 81 ? " (click to edit Soprano)" : "")
                    } else {
                        let sk = backend.state.skeleton
                        root.hoverInfo = "Beat #" + (b + 1) + (sk && sk[b] ? (" · " + sk[b].roman) : "") + " (click: inspect · R-click: fermata)"
                    }
                }
                onExited: { root.hoverBeat = -1; root.hoverMidi = -1; root.hoverInfo = ""; if (!root.staffMode) canvas.requestPaint() }
                onClicked: (mouse) => {
                    let wx = mouse.x + flick.contentX, wy = mouse.y + flick.contentY
                    let nB = root.beatCount(), ox = root.staffMode ? 94 : keyStripWidth, b = Math.floor((wx - ox) / beatWidth)
                    if (b < 0 || b >= nB) return
                    backend.selectedBeat = b
                    if (mouse.button === Qt.RightButton) { backend.toggleBeatFermata(b); return }
                    if (!root.staffMode && wy >= headerHeight && wy <= headerHeight + totalSemis * rowHeight) {
                        let m = maxMidi - Math.floor((wy - headerHeight) / rowHeight)
                        if (m >= 60 && m <= 81) backend.setBeatPitch(b, m)
                    }
                }
            }
        }
    }
}
