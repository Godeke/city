export class DialogueUI {
  constructor(container, hooks) {
    this.el = container;
    this.hooks = hooks;
    this.current = null;
  }

  open(payload) {
    this.current = payload;
    this.el.classList.add('open');
    this.render();
  }

  close() {
    this.current = null;
    this.el.classList.remove('open');
    this.el.innerHTML = '';
  }

  render() {
    const d = this.current;
    if (!d) return;
    const topics = [
      ['greeting', 'Intro'],
      ['family', 'Family & Ancestors'],
      ['work', 'Work & Craft'],
      ['history', 'City History'],
      ['distant', 'Distant Lands'],
      ['rumors', 'Local Rumors'],
    ];

    const satchelList = (d.satchel || []).map((s) => `${s.name} ×${s.qty}`).join(', ');
    const carryText = d.carried_item ? `Carrying: ${d.carried_item.replace('_', ' ')}` : null;

    this.el.innerHTML = `
      <div class="modal-header">
        <div>
          <div class="modal-title">${d.speaker_name}</div>
          <div class="meta">${d.profession} • ${d.activity} • Traits: ${d.traits.join(', ')}</div>
          <div class="meta" style="color:var(--text);margin-top:4px;">
            Mood <strong>${Math.round(d.mood ?? 75)}%</strong> •
            Hunger <strong>${Math.round(d.hunger ?? 20)}%</strong> •
            Energy <strong>${Math.round(d.energy ?? 80)}%</strong> •
            Purse <strong>${d.coin ?? 0}s</strong>
            ${carryText ? ` • <span class="badge">${carryText}</span>` : ''}
            ${satchelList ? ` • Satchel: <em>${satchelList}</em>` : ''}
          </div>
        </div>
        <div style="display:flex;gap:6px;">
          <button id="dlg-tree-btn" class="btn-secondary">Family Tree</button>
          <button id="dlg-close-btn" class="btn-secondary">✕</button>
        </div>
      </div>

      <div class="dialogue-speech">"${d.text}"</div>

      <div class="topic-row">
        ${topics
          .map(
            ([id, label]) =>
              `<button class="btn-secondary ${d.topic === id ? 'active' : ''}" data-topic="${id}">${label}</button>`
          )
          .join('')}
      </div>

      ${d.facts_learned && d.facts_learned.length > 0 ? `
        <div class="facts-box">
          <div class="facts-title">Recorded in Investigative Journal</div>
          ${d.facts_learned
            .map(
              (f) => `
              <div class="fact-item">
                <span class="badge">${f.category}</span>
                <strong>${f.subject}</strong> — ${f.text}
                <span class="meta">(${f.source}, ${f.confidence}% conf.)</span>
              </div>
            `
            )
            .join('')}
        </div>
      ` : ''}

      ${d.can_trade && d.shop_goods.length > 0 ? `
        <div class="trade-box">
          <div class="facts-title">${d.trade_cart_id !== null ? 'Street Food Cart Stock' : 'Shop Stock Counter'}</div>
          <div class="trade-grid">
            ${d.shop_goods
              .map(
                (g) => `
                <button class="btn-secondary trade-btn" data-buy="${g.id}">
                  <span>${g.name} <small style="color:var(--muted);">(×${g.qty})</small></span>
                  <strong>${g.price}s</strong>
                </button>
              `
              )
              .join('')}
          </div>
        </div>
      ` : ''}
    `;

    this.el.querySelector('#dlg-close-btn').addEventListener('click', () => this.close());
    this.el.querySelector('#dlg-tree-btn').addEventListener('click', () => {
      if (this.hooks.onInspectCitizen) this.hooks.onInspectCitizen(d.citizen_id);
    });
    this.el.querySelectorAll('[data-topic]').forEach((btn) => {
      btn.addEventListener('click', () => {
        if (this.hooks.onAskTopic) this.hooks.onAskTopic(d.citizen_id, btn.dataset.topic);
      });
    });
    this.el.querySelectorAll('[data-buy]').forEach((btn) => {
      btn.addEventListener('click', () => {
        if (this.hooks.onBuy) {
          this.hooks.onBuy(btn.dataset.buy, d.trade_building_id, d.trade_cart_id, d.citizen_id);
        }
      });
    });
  }
}
