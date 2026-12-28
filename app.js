const one = s => document.querySelector(s)
const lang = one('#language')
const params = new URLSearchParams(location.search)
function setLanguage(english) {
  document.documentElement.lang = english ? 'en' : 'zh-CN'
  for (const link of document.querySelectorAll('[data-en]')) {
    link.dataset.zh ||= link.href
    link.href = english ? link.dataset.en : link.dataset.zh
  }
}
setLanguage(params.has('lang') ? params.get('lang') === 'en' : !navigator.language.startsWith('zh'))
lang.onclick = () => {
  setLanguage(document.documentElement.lang !== 'en')
  const url = new URL(location.href)
  url.searchParams.set('lang', document.documentElement.lang === 'en' ? 'en' : 'zh')
  history.replaceState(null, '', url)
}
const preview = one('#preview')
const buttons = [...document.querySelectorAll('[data-img]')]
buttons.forEach((tab, i) => {
  tab.onclick = () => {
    buttons.forEach(button => button.setAttribute('aria-pressed', String(tab === button)))
    preview.src = tab.dataset.img + '.png'
    preview.alt = tab.innerText
    one('.count').textContent = '0' + (i+1) + ' / 04'
  }
})
const dialog = one('dialog')
one('#expand').onclick = () => {
  one('dialog img').src = preview.src
  one('dialog img').alt = preview.alt
  dialog.showModal()
}
one('#close').onclick = () => dialog.close()
dialog.onclick = e => { if (e.target === dialog) dialog.close() }
