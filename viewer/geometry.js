export function mapClientToRelative(streamImg, clientX, clientY) {
    const rect = streamImg.getBoundingClientRect();
    const natW = streamImg.naturalWidth;
    const natH = streamImg.naturalHeight;
    const boxW = rect.width;
    const boxH = rect.height;

    if (!natW || !natH || !boxW || !boxH) return null;

    const arImg = natW / natH;
    const arBox = boxW / boxH;
    let drawW;
    let drawH;
    let offsetX;
    let offsetY;

    if (arImg > arBox) {
        drawW = boxW;
        drawH = boxW / arImg;
        offsetX = 0;
        offsetY = (boxH - drawH) / 2;
    } else {
        drawH = boxH;
        drawW = boxH * arImg;
        offsetY = 0;
        offsetX = (boxW - drawW) / 2;
    }

    const relX = clientX - rect.left - offsetX;
    const relY = clientY - rect.top - offsetY;

    if (relX < 0 || relY < 0 || relX > drawW || relY > drawH) return null;

    return {
        x: relX / drawW,
        y: relY / drawH,
        rect,
        drawW,
        drawH,
        offsetX,
        offsetY,
        relX,
        relY
    };
}

export function distance(a, b) {
    return Math.hypot((a.x || 0) - (b.x || 0), (a.y || 0) - (b.y || 0));
}

export function midpoint(a, b) {
    return {
        x: (a.clientX + b.clientX) / 2,
        y: (a.clientY + b.clientY) / 2
    };
}

export function makePseudoPointer(base, clientX, clientY, pointerType) {
    return {
        clientX,
        clientY,
        pointerType,
        pressure: base && typeof base.pressure === 'number' ? base.pressure : 0
    };
}

export function touchListMidpoint(touches) {
    if (!touches || touches.length < 2) return null;
    const a = touches[0];
    const b = touches[1];
    return {
        x: (a.clientX + b.clientX) / 2,
        y: (a.clientY + b.clientY) / 2
    };
}

export function touchListDistance(touches) {
    if (!touches || touches.length < 2) return 0;
    const a = touches[0];
    const b = touches[1];
    return Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
}
