export function getViewerDom() {
    return {
        container: document.getElementById('stream-container'),
        streamImg: document.getElementById('stream'),
        cursor: document.getElementById('virtual-cursor'),
        info: document.getElementById('info'),
        authOverlay: document.getElementById('auth-overlay'),
        authForm: document.getElementById('auth-form'),
        authPassword: document.getElementById('auth-password'),
        authError: document.getElementById('auth-error')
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

export function showAuthOverlay(overlayElement) {
    overlayElement.classList.remove('hidden');
}

export function hideAuthOverlay(overlayElement) {
    overlayElement.classList.add('hidden');
}

export function showAuthError(errorElement, message) {
    errorElement.textContent = message;
    errorElement.classList.remove('hidden');
}

export function hideAuthError(errorElement) {
    errorElement.textContent = '';
    errorElement.classList.add('hidden');
}
