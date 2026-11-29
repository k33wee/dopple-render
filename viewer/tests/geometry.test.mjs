// Viewer-side half of the pointer pipeline: client coordinates -> 0..1 relative
// to the picture. Run with `node --test viewer/tests/` (no dependencies).
import test from "node:test";
import assert from "node:assert/strict";

import { mapClientToRelative } from "../geometry.js";

/** An <img> showing a `width`x`height` frame inside a `box` at (`left`, `top`). */
function streamImg({ width, height, box, left = 0, top = 0 }) {
    return {
        naturalWidth: width,
        naturalHeight: height,
        getBoundingClientRect: () => ({
            left,
            top,
            width: box[0],
            height: box[1],
            right: left + box[0],
            bottom: top + box[1],
        }),
    };
}

// This machine's ultrawide on an iPad-ish 4:3 viewport: letterboxed top and bottom.
const ULTRAWIDE_ON_IPAD = streamImg({
    width: 3440,
    height: 1440,
    box: [2048, 1536],
});
const ULTRAWIDE_DRAW_HEIGHT = 2048 / (3440 / 1440);
const ULTRAWIDE_OFFSET_Y = (1536 - ULTRAWIDE_DRAW_HEIGHT) / 2;

test("the center of the picture maps to (0.5, 0.5)", () => {
    const mapped = mapClientToRelative(
        ULTRAWIDE_ON_IPAD,
        1024,
        ULTRAWIDE_OFFSET_Y + ULTRAWIDE_DRAW_HEIGHT / 2,
    );
    assert.ok(mapped);
    assert.ok(Math.abs(mapped.x - 0.5) < 1e-9);
    assert.ok(Math.abs(mapped.y - 0.5) < 1e-9);
});

test("picture corners map to exactly 0 and 1", () => {
    // 2:1 in a 4:3 box letterboxes by whole pixels, so the edges are exact.
    const twoToOne = streamImg({ width: 2048, height: 1024, box: [2048, 1536] });
    const topLeft = mapClientToRelative(twoToOne, 0, 256);
    const bottomRight = mapClientToRelative(twoToOne, 2048, 1280);
    assert.deepEqual([topLeft.x, topLeft.y], [0, 0]);
    assert.deepEqual([bottomRight.x, bottomRight.y], [1, 1]);
});

test("letterbox bars are not part of the picture", () => {
    assert.equal(mapClientToRelative(ULTRAWIDE_ON_IPAD, 1024, ULTRAWIDE_OFFSET_Y - 1), null);
    assert.equal(
        mapClientToRelative(ULTRAWIDE_ON_IPAD, 1024, ULTRAWIDE_OFFSET_Y + ULTRAWIDE_DRAW_HEIGHT + 1),
        null,
    );
});

test("a scaled display is mapped by aspect ratio, so 125 % scaling is irrelevant", () => {
    // The same screen advertised as physical (3440x1440) or logical (2752x1152)
    // pixels must give the same relative position for the same finger position.
    const physical = streamImg({ width: 3440, height: 1440, box: [2048, 1536] });
    const logical = streamImg({ width: 2752, height: 1152, box: [2048, 1536] });
    for (const x of [0, 512, 1024, 1536, 2047]) {
        const a = mapClientToRelative(physical, x, ULTRAWIDE_OFFSET_Y + 100);
        const b = mapClientToRelative(logical, x, ULTRAWIDE_OFFSET_Y + 100);
        assert.ok(Math.abs(a.x - b.x) < 1e-9, `x=${x}`);
        assert.ok(Math.abs(a.y - b.y) < 1e-9, `y at x=${x}`);
    }
});

test("a tall picture in a wide viewport is pillarboxed left and right", () => {
    const portraitWindow = streamImg({ width: 1080, height: 1920, box: [2048, 1536] });
    const drawWidth = 1536 * (1080 / 1920);
    const offsetX = (2048 - drawWidth) / 2;

    const mapped = mapClientToRelative(portraitWindow, offsetX + drawWidth / 2, 768);
    assert.ok(Math.abs(mapped.x - 0.5) < 1e-9);
    assert.ok(Math.abs(mapped.y - 0.5) < 1e-9);
    assert.equal(mapClientToRelative(portraitWindow, offsetX - 1, 768), null);
    assert.equal(mapClientToRelative(portraitWindow, offsetX + drawWidth + 1, 768), null);
});

test("the element's position on the page is subtracted", () => {
    const offset = streamImg({ width: 1920, height: 1080, box: [1920, 1080], left: 100, top: 50 });
    const mapped = mapClientToRelative(offset, 100 + 480, 50 + 270);
    assert.ok(mapped);
    assert.ok(Math.abs(mapped.x - 0.25) < 1e-9);
    assert.ok(Math.abs(mapped.y - 0.25) < 1e-9);
});

test("a non-fractionally fitting picture still fills one axis exactly", () => {
    // 2752x1152 in 2048x1536: 2.389 > 1.333, so width fills and height is letterboxed.
    const img = streamImg({ width: 2752, height: 1152, box: [2048, 1536] });
    const rightEdge = mapClientToRelative(img, 2048, 768);
    assert.equal(rightEdge.x, 1);
    const atQuarter = mapClientToRelative(img, 512, 768);
    assert.ok(Math.abs(atQuarter.x - 0.25) < 1e-9);
});

test("nothing maps before the stream has loaded", () => {
    assert.equal(mapClientToRelative(streamImg({ width: 0, height: 0, box: [2048, 1536] }), 10, 10), null);
    assert.equal(
        mapClientToRelative(streamImg({ width: 3440, height: 1440, box: [0, 0] }), 10, 10),
        null,
    );
});

test("every point inside the picture yields values within 0..1", () => {
    for (let x = 0; x <= 2048; x += 64) {
        for (let y = 0; y <= 1536; y += 64) {
            const mapped = mapClientToRelative(ULTRAWIDE_ON_IPAD, x, y);
            if (!mapped) continue;
            assert.ok(mapped.x >= 0 && mapped.x <= 1, `x=${x}`);
            assert.ok(mapped.y >= 0 && mapped.y <= 1, `y=${y}`);
        }
    }
});
