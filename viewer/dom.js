export function getViewerDom() {
    return {
        container: document.getElementById('stream-container'),
        streamImg: document.getElementById('stream'),
        cursor: document.getElementById('virtual-cursor'),
        info: document.getElementById('info')
    };
}

export function showInfo(infoElement, message, isError) {
    infoElement.textContent = message;
    infoElement.className = isError ? 'error' : 'info';
}
