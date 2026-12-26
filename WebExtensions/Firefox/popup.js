//  点工具栏图标时的小窗：连上 Tai 没有、扩展发送什么
const t = (key) => chrome.i18n.getMessage(key);
const state = document.getElementById('state');
const help = document.getElementById('help');

document.documentElement.lang = chrome.i18n.getUILanguage();
document.querySelectorAll('[data-t]').forEach((e) => { e.textContent = t(e.dataset.t); });

/**
 * @param {String} now 'on' 已连接 | 'sleep' Tai 暂停计时 | 'off' 没有连接
 */
function show(now) {
    state.className = now;
    state.querySelector('b').textContent = t({ on: 'popOn', sleep: 'popSleep' }[now] ?? 'popOff');
    help.hidden = now === 'on' || now === 'sleep';
    help.textContent = help.hidden ? '' : t('popHelp');
}

function ask() {
    chrome.runtime.sendMessage('state', (now) => {
        //  后台还没启动好时会有 lastError，读一下避免报错
        show(chrome.runtime.lastError ? 'off' : now);
    });
}

ask();
setInterval(ask, 1000);
