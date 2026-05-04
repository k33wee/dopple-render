export function preventEvt(e) {
    e.preventDefault();
    e.stopPropagation();
}

export function installNativeInteractionGuards(streamImg) {
    const suppressNativeInteraction = e => {
        preventEvt(e);
    };

    [
        'click',
        'dblclick',
        'auxclick',
        'contextmenu',
        'dragstart',
        'selectstart',
        'gesturestart',
        'gesturechange',
        'gestureend',
        'wheel'
    ].forEach(evtName => {
        streamImg.addEventListener(evtName, suppressNativeInteraction, {
            capture: true,
            passive: false
        });
    });

    streamImg.oncontextmenu = e => {
        e.preventDefault();
        return false;
    };
}
