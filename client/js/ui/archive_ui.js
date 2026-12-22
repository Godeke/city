export class ArchiveUI {
  constructor(container, hooks) {
    this.el = container;
    this.hooks = hooks;
    this.isOpen = false;
    this.tab = 'journal'; // 'journal' | 'books' | 'genealogy' | 'census'
    this.books = [];
    this.society = null;
    this.journalFacts = [];
    this.selectedCitizen = null;
    this.selectedBookIdx = 0;
    this.economy = null;
  }

  async refreshEconomy() {
    const r = await fetch('/api/economy');
    if (r.ok) {
      this.economy = await r.json();
      if (this.isOpen && this.tab === 'economy') this.render();
    }
  }

  setData({ books, society }) {
    if (books) this.books = books;
    if (society) this.society = society;
  }

  recordFacts(facts) {
    for (const f of facts || []) {
      if (!this.journalFacts.some((x) => x.id === f.id)) {
        this.journalFacts.unshift(f);
      }
    }
    if (this.isOpen && this.tab === 'journal') this.render();
  }

  async openCitizen(citizenId) {
    const res = await fetch(`/api/citizen?id=${citizenId}`);
    if (res.ok) {
      this.selectedCitizen = await res.json();
      this.tab = 'genealogy';
      this.isOpen = true;
      this.el.classList.add('open');
      this.render();
    }
  }

  toggle(forceTab = null) {
    if (forceTab) {
      this.tab = forceTab;
      this.isOpen = true;
    } else {
      this.isOpen = !this.isOpen;
    }
    this.el.classList.toggle('open', this.isOpen);
    if (this.isOpen) {
      if (this.tab === 'economy') this.refreshEconomy();
      this.render();
    }
  }

  close() {
    this.isOpen = false;
    this.el.classList.remove('open');
  }

  render() {
    if (!this.isOpen) return;
    this.el.innerHTML = `
      <div class="archive-window">
        <div class="modal-header">
          <div class="modal-title">Chronicles, Genealogy & Investigative Journal</div>
          <button id="arc-close" class="btn-secondary">Close [J]</button>
        </div>

        <div class="topic-row" style="margin-bottom:12px;">
          <button class="btn-secondary ${this.tab === 'journal' ? 'active' : ''}" data-tab="journal">Journal (${this.journalFacts.length})</button>
          <button class="btn-secondary ${this.tab === 'books' ? 'active' : ''}" data-tab="books">Grand Archive Books (${this.books.length})</button>
          <button class="btn-secondary ${this.tab === 'genealogy' ? 'active' : ''}" data-tab="genealogy">Family Tree & Bio</button>
          <button class="btn-secondary ${this.tab === 'census' ? 'active' : ''}" data-tab="census">Society Census</button>
          <button class="btn-secondary ${this.tab === 'economy' ? 'active' : ''}" data-tab="economy">Economy & Supply</button>
        </div>

        <div class="archive-body" id="arc-body"></div>
      </div>
    `;

    this.el.querySelector('#arc-close').addEventListener('click', () => this.close());
    this.el.querySelectorAll('[data-tab]').forEach((b) => {
      b.addEventListener('click', () => {
        this.tab = b.dataset.tab;
        if (this.tab === 'economy') this.refreshEconomy();
        this.render();
      });
    });

    const body = this.el.querySelector('#arc-body');
    if (this.tab === 'journal') {
      if (this.journalFacts.length === 0) {
        body.innerHTML = `<p class="meta">Your traveler's journal is empty. Walk up to citizens and press <strong>[E]</strong> to learn about family lineages, city eras, rumors, and distant lands.</p>`;
      } else {
        body.innerHTML = this.journalFacts
          .map(
            (f) => `
            <div class="card">
              <div class="card-header">
                <span class="card-title">${f.subject}</span>
                <span class="badge">${f.category} • ${f.source}</span>
              </div>
              <div class="meta" style="color:var(--text);">${f.text}</div>
            </div>
          `
          )
          .join('');
      }
    } else if (this.tab === 'books') {
      const book = this.books[this.selectedBookIdx] || this.books[0];
      body.innerHTML = `
        <div class="book-layout">
          <div class="book-list">
            ${this.books
              .map(
                (b, i) => `
                <div class="card clickable ${i === this.selectedBookIdx ? 'selected' : ''}" data-bidx="${i}">
                  <div class="card-title">${b.title}</div>
                  <div class="meta">${b.category} • Y${b.year_written}</div>
                </div>
              `
              )
              .join('')}
          </div>
          <div class="book-reader">
            ${book ? `
              <h3 style="margin-top:0;color:var(--gold-bright);">${book.title}</h3>
              <div class="meta" style="margin-bottom:10px;">By ${book.author} • Year ${book.year_written}</div>
              ${book.chapters.map((ch) => `<p class="book-para">${ch}</p>`).join('')}
            ` : '<p class="meta">No books loaded.</p>'}
          </div>
        </div>
      `;
      body.querySelectorAll('[data-bidx]').forEach((c) => {
        c.addEventListener('click', () => {
          this.selectedBookIdx = Number(c.dataset.bidx);
          this.render();
        });
      });
    } else if (this.tab === 'genealogy') {
      const c = this.selectedCitizen;
      if (!c) {
        body.innerHTML = `
          <p class="meta">Click "Family Tree" while speaking to any citizen — or load Citizen #0 below to explore the city's multi-generational lineages.</p>
          <button id="load-sample-cit" class="btn-primary">Inspect Founding Ancestor #0</button>
        `;
        body.querySelector('#load-sample-cit').addEventListener('click', () => this.openCitizen(0));
      } else {
        const refChips = (arr) =>
          arr.length === 0
            ? '<span class="meta">None recorded</span>'
            : arr
                .map(
                  (p) =>
                    `<button class="btn-secondary chip" data-cid="${p.id}">${p.name} (${p.alive ? p.profession : `Y${p.birth_year}–${p.death_year}`})</button>`
                )
                .join(' ');
        body.innerHTML = `
          <div class="card">
            <div class="card-header">
              <span class="card-title" style="font-size:16px;">${c.name}</span>
              <span class="badge">${c.alive ? `Age ${c.age} • Gen ${c.generation}` : `Deceased Y${c.death_year} • Gen ${c.generation}`}</span>
            </div>
            <div class="meta">${c.profession} • ${c.education} • Home: ${c.home_name} • Work: ${c.workplace_name}</div>
            <div class="meta">Traits: <strong>${c.traits.join(', ')}</strong> • Coin: ${c.coin}s</div>
          </div>

          <h3>Parents</h3>
          <div class="chip-row">${refChips(c.parents)}</div>
          <h3>Spouse</h3>
          <div class="chip-row">${c.spouse ? refChips([c.spouse]) : '<span class="meta">Unmarried</span>'}</div>
          <h3>Children</h3>
          <div class="chip-row">${refChips(c.children)}</div>
          <h3>Friends & Rivals</h3>
          <div class="chip-row">${refChips(c.friends)}</div>
          ${c.rivals.length ? `<div class="chip-row" style="margin-top:6px;">Rivals: ${refChips(c.rivals)}</div>` : ''}

          <h3>Life Chronicle</h3>
          ${c.biography.map((e) => `<div class="stat-row"><span>Year ${e.year}</span><span style="text-align:right;max-width:78%;">${e.text}</span></div>`).join('')}
        `;
        body.querySelectorAll('[data-cid]').forEach((btn) => {
          btn.addEventListener('click', () => this.openCitizen(Number(btn.dataset.cid)));
        });
      }
    } else if (this.tab === 'census' && this.society) {
      const s = this.society;
      body.innerHTML = `
        <div class="stat-row"><span>Current Year</span><strong>Year ${s.current_year}</strong></div>
        <div class="stat-row"><span>Generations Simulated</span><strong>${s.generations} generations</strong></div>
        <div class="stat-row"><span>Living Citizens (100% Real Agents)</span><strong>${s.living_count}</strong></div>
        <div class="stat-row"><span>Recorded Deceased Ancestors</span><strong>${s.ancestors_count}</strong></div>
        <div class="stat-row"><span>Total Citizens in Family Graph</span><strong>${s.total_recorded}</strong></div>
        <h3>Workforce Breakdown</h3>
        ${(s.professions || [])
          .map((p) => `<div class="stat-row"><span>${p.name}</span><strong>${p.count}</strong></div>`)
          .join('')}
      `;
    } else if (this.tab === 'economy') {
      const e = this.economy;
      if (!e) {
        body.innerHTML = '<p class="meta">Loading live supply chain & shop inventories...</p>';
      } else {
        body.innerHTML = `
          <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px;">
            <span class="meta">Live flow of raw materials, crafted goods, food carts & household pantries</span>
            <button id="econ-refresh" class="btn-secondary">Refresh</button>
          </div>
          <div class="stat-row"><span>Physical Deliveries Completed</span><strong>${e.total_deliveries}</strong></div>
          <div class="stat-row"><span>Active Haulers in Transit</span><strong>${e.active_hauls}</strong></div>
          <div class="stat-row"><span>Total Meals Eaten</span><strong>${e.total_meals_eaten} (${e.total_family_dinners} family dinners)</strong></div>
          <div class="stat-row"><span>Household Pantries</span><strong>${e.households.total_homes - e.households.low_food_homes}/${e.households.total_homes} stocked (${e.households.low_food_homes} low food, ${e.households.low_firewood_homes} low wood)</strong></div>

          ${e.shortages && e.shortages.length > 0 ? `
            <h3>Recent Shortage Notices</h3>
            ${e.shortages.slice(-5).reverse().map((s) => `<div class="meta" style="color:var(--danger);">• ${s}</div>`).join('')}
          ` : ''}

          <h3>City-Wide Goods & Dynamic Prices</h3>
          ${(e.goods || []).map((g) => `<div class="stat-row"><span>${g.name}</span><strong>${g.total_qty} units • ${g.price}s</strong></div>`).join('')}

          <h3>Street Food Carts</h3>
          ${(e.food_carts || []).map((c) => `
            <div class="card">
              <div class="card-header"><span class="card-title">${c.name}</span><span class="badge">${c.coin ?? 0}s</span></div>
              <div class="meta">${(c.items || []).map((i) => `${i.name} ×${i.qty}`).join(' · ') || 'Sold out — awaiting restock'}</div>
            </div>
          `).join('')}

          <h3>Workshops, Warehouses & Farms</h3>
          ${(e.shops || []).map((sh) => `
            <div class="card">
              <div class="card-header"><span class="card-title">${sh.name} (${sh.kind})</span><span class="meta">${sh.coin}s</span></div>
              <div class="meta">${(sh.items || []).map((i) => `${i.name} ×${i.qty}`).join(' · ') || 'Empty stockroom'}</div>
            </div>
          `).join('')}
        `;
        body.querySelector('#econ-refresh').addEventListener('click', () => this.refreshEconomy());
      }
    }
  }
}
