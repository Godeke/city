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
      ['patron', 'Vanished Patron'],
      ['case', 'Investigate Case'],
      ['ambitions', 'Ambitions'],
      ['factions', 'Guilds & Council'],
      ['gossip', 'Gossip & Ties'],
      ['family', 'Family'],
      ['work', 'Work'],
      ['history', 'History'],
      ['distant', 'Distant Lands'],
      ['rumors', 'Rumors'],
    ];

    const satchelList = (d.satchel || []).map((s) => `${s.name} ×${s.qty}`).join(', ');
    const carryText = d.carried_item ? `Carrying: ${d.carried_item.replace('_', ' ')}` : null;

    const affiliations = [
      d.council_title ? `<span class="badge council">${d.council_title}</span>` : null,
      d.guild_name ? `<span class="badge">${d.rank || 'Member'} • ${d.guild_name}</span>` : null,
      d.house_name ? `<span class="badge aging">${d.house_name}</span>` : null,
    ].filter(Boolean).join(' ');

    this.el.innerHTML = `
      <div class="modal-header">
        <div>
          <div class="modal-title">${d.speaker_name}</div>
          <div class="meta">${d.profession} • ${d.activity} • Traits: ${d.traits.join(', ')}</div>
          ${affiliations ? `<div style="margin-top:4px;display:flex;flex-wrap:wrap;gap:5px;">${affiliations}</div>` : ''}
          ${d.goal_title ? `
            <div class="meta" style="color:var(--gold-bright);margin-top:4px;">
              Known Ambition: <strong>${d.goal_title}</strong> (${d.goal_progress ?? 0}%)
            </div>
          ` : ''}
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

      ${d.notebook_updates && d.notebook_updates.length > 0 ? `
        <div class="delta-banner">
          <strong>Notebook Updated:</strong> ${d.notebook_updates.join(' · ')}
        </div>
      ` : ''}

      ${d.lodging_tavern_id !== null && d.lodging_tavern_id !== undefined ? `
        <div class="favor-box">
          <div class="facts-title">Innkeeper's Lodging Desk — ${d.lodging_tavern_name}</div>
          <div style="display:flex;gap:6px;flex-wrap:wrap;">
            ${d.is_home_inn ? `
              <button class="btn-primary" id="dlg-pay-tab">Pay Weekly Inn Tab</button>
              <button class="btn-secondary" id="dlg-rest-inn">Rest in Rented Room</button>
            ` : `
              <button class="btn-primary" id="dlg-transfer-inn">Move My Lodging Here</button>
            `}
          </div>
        </div>
      ` : ''}

      ${d.direction_targets && d.direction_targets.length > 0 ? `
        <div class="favor-box">
          <div class="facts-title">Ask for Landmark Directions</div>
          <div style="display:flex;gap:6px;align-items:center;flex-wrap:wrap;">
            <select id="dlg-dir-select" style="flex:1;min-width:180px;background:#182130;color:var(--text);border:1px solid rgba(255,255,255,0.16);border-radius:6px;padding:5px 8px;font-size:12px;">
              ${d.direction_targets.map((t) => `<option value="${t.building_id}">${t.label}</option>`).join('')}
            </select>
            <button class="btn-secondary" id="dlg-ask-dir">Ask Directions</button>
          </div>
        </div>
      ` : ''}

      ${d.deliverable_favors && d.deliverable_favors.length > 0 ? `
        <div class="favor-box">
          <div class="facts-title">Active Favor — Ready to Deliver</div>
          ${d.deliverable_favors
            .map(
              (f) => `
              <div class="card">
                <div class="card-header">
                  <span class="card-title">${f.title}</span>
                  <span class="badge">+${f.reward_coin}s</span>
                </div>
                <div class="meta">${f.description}</div>
                <div style="margin-top:6px;">
                  <button class="btn-primary" data-complete-favor="${f.id}">Complete Favor</button>
                </div>
              </div>
            `
            )
            .join('')}
        </div>
      ` : ''}

      ${d.favor_offer ? `
        <div class="favor-box">
          <div class="facts-title">Personal Favor Offered (${d.favor_offer.kind})</div>
          <div class="card">
            <div class="card-header">
              <span class="card-title">${d.favor_offer.title}</span>
              <span class="badge">${d.favor_offer.reward_coin}s + Standing</span>
            </div>
            <div class="meta">${d.favor_offer.description}</div>
            <div style="margin-top:6px;">
              <button class="btn-secondary" id="dlg-accept-favor">Accept Favor</button>
            </div>
          </div>
        </div>
      ` : ''}

      ${d.confront_cases && d.confront_cases.length > 0 ? `
        <div class="favor-box">
          <div class="facts-title">Private Confrontation (Use Your Evidence)</div>
          ${d.confront_cases
            .map(
              (c) => `
              <div class="card">
                <div class="card-header">
                  <span class="card-title">${c.title}</span>
                  ${c.confessed ? '<span class="badge fresh">Confessed</span>' : '<span class="badge aging">Suspect?</span>'}
                </div>
                <div style="margin-top:6px;display:flex;flex-wrap:wrap;gap:5px;">
                  <button class="btn-primary" data-confront="${c.case_id}" data-action="press">Press for Confession</button>
                  <button class="btn-secondary" data-confront="${c.case_id}" data-action="subdue">Subdue (Last Resort)</button>
                  <button class="btn-secondary" data-confront="${c.case_id}" data-action="hush_money">Take Hush Money (+${c.hush_bribe}s)</button>
                </div>
              </div>
            `
            )
            .join('')}
        </div>
      ` : ''}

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
    const accBtn = this.el.querySelector('#dlg-accept-favor');
    if (accBtn) {
      accBtn.addEventListener('click', () => {
        if (this.hooks.onAcceptFavor) this.hooks.onAcceptFavor(d.citizen_id);
      });
    }
    this.el.querySelectorAll('[data-complete-favor]').forEach((btn) => {
      btn.addEventListener('click', () => {
        if (this.hooks.onCompleteFavor) {
          this.hooks.onCompleteFavor(Number(btn.dataset.completeFavor), d.citizen_id);
        }
      });
    });
    this.el.querySelectorAll('[data-confront]').forEach((btn) => {
      btn.addEventListener('click', () => {
        if (this.hooks.onConfrontSuspect) {
          this.hooks.onConfrontSuspect(Number(btn.dataset.confront), d.citizen_id, btn.dataset.action);
        }
      });
    });
    this.el.querySelector('#dlg-pay-tab')?.addEventListener('click', () => {
      if (this.hooks.onPayInnTab) this.hooks.onPayInnTab();
    });
    this.el.querySelector('#dlg-rest-inn')?.addEventListener('click', () => {
      if (this.hooks.onRestAtInn) this.hooks.onRestAtInn();
    });
    this.el.querySelector('#dlg-transfer-inn')?.addEventListener('click', () => {
      if (this.hooks.onTransferLodging) this.hooks.onTransferLodging(d.lodging_tavern_id, d.citizen_id);
    });
    this.el.querySelector('#dlg-ask-dir')?.addEventListener('click', () => {
      const sel = this.el.querySelector('#dlg-dir-select');
      if (sel && this.hooks.onAskDirections) {
        this.hooks.onAskDirections(d.citizen_id, Number(sel.value));
      }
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
