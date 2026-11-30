(() => {
  const search = document.querySelector('#guide-search');
  const result = document.querySelector('#guide-results');
  const tasks = [...document.querySelectorAll('section.task')];
  const chapters = [...document.querySelectorAll('article.chapter')];
  let view = 'all';
  document.querySelector('.guide-chapters').open = !matchMedia('(max-width:760px)').matches;
  function apply() {
    const query = search.value.trim().toLocaleLowerCase();
    let count = 0;
    for (const task of tasks) {
      task.hidden = (view === 'dipole' && !task.dataset.dipole) || !task.textContent.toLocaleLowerCase().includes(query);
      if (!task.hidden) count++;
    }
    for (const chapter of chapters) chapter.hidden = ![...chapter.querySelectorAll('section.task')].some(task => !task.hidden);
    document.body.dataset.view = view;
    for (const button of document.querySelectorAll('button[data-view]')) button.setAttribute('aria-pressed', String(button.dataset.view === view));
    result.textContent = count + ' topics · ' + (view === 'all' ? 'complete guide' : 'Dipole additions and changed controls');
  }
  search.addEventListener('input', apply);
  for (const button of document.querySelectorAll('button[data-view]')) button.addEventListener('click', () => { view = button.dataset.view; apply(); });
  document.addEventListener('click', event => {
    const anchor = event.target.closest('a[href^="#"]');
    if (!anchor) return;
    const target = document.getElementById(anchor.hash.slice(1));
    if (target?.closest('[hidden]')) { view = 'all'; search.value = ''; apply(); }
  });
  document.querySelector('#guide-theme').addEventListener('click', () => {
    const root = document.documentElement;
    const dark = root.dataset.theme ? root.dataset.theme === 'dark' : matchMedia('(prefers-color-scheme: dark)').matches;
    root.dataset.theme = dark ? 'light' : 'dark';
  });
  document.querySelector('#guide-print').addEventListener('click', () => { view = 'all'; search.value = ''; apply(); window.print(); });
  apply();
})();
