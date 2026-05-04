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
    infoElement.classList.remove('error', 'info', 'hidden');
    infoElement.classList.add(isError ? 'error' : 'info');
}

export function hideInfo(infoElement) {
    infoElement.textContent = '';
    infoElement.classList.add('hidden');
}
