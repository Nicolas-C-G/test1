'use strict';

const app = document.querySelector('#app');
const message = document.querySelector('#message');
const money = new Intl.NumberFormat('es-CL', { style: 'currency', currency: 'CLP' });
const limit = 5000;

function node(tag, text, parent = app) {
  const element = document.createElement(tag);
  if (text !== null) element.textContent = text;
  parent.append(element);
  return element;
}

function button(text, action, parent = app) {
  const element = node('button', text, parent);
  element.type = 'button';
  element.addEventListener('click', action);
  return element;
}

async function request(path, data) {
  const response = await fetch(path, data === undefined ? {} : {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(data)
  });
  const result = await response.json();
  if (!response.ok) throw new Error(result.error || 'No pudimos completar la solicitud.');
  return result;
}

async function store() {
  const catalog = await request('/api/catalog');
  const saved = JSON.parse(sessionStorage.getItem('circuito-cart') || '{}');
  const cart = new Map(catalog.filter(p => Number.isInteger(saved[p.id]) && saved[p.id] >= 1 && saved[p.id] <= 10)
    .map(p => [p.id, saved[p.id]]));
  let attempt = sessionStorage.getItem('circuito-attempt');
  let busy = false;
  let total = 0;

  node('h1', 'Componentes electrónicos');
  const products = node('section', null);
  products.className = 'products';
  for (const product of catalog) {
    const card = node('article', null, products);
    node('h2', product.name, card);
    node('p', money.format(product.price), card);
    button('Agregar', () => change(product.id, Math.min(10, (cart.get(product.id) || 0) + 1)), card)
      .setAttribute('aria-label', 'Agregar ' + product.name);
  }
  const region = node('section', null);
  region.className = 'cart';
  node('h2', 'Carrito', region);
  node('p', 'Máximo por pedido: ' + money.format(limit), region);
  const rows = node('div', null, region);
  const summary = node('p', null, region);
  const warning = node('p', null, region);
  warning.setAttribute('role', 'status');
  const checkout = button('Ir a pagar', async () => {
    if (busy) return;
    busy = true;
    checkout.disabled = true;
    message.textContent = '';
    try {
      attempt ||= crypto.randomUUID();
      sessionStorage.setItem('circuito-attempt', attempt);
      const lines = Array.from(cart, ([id, quantity]) => ({ id, quantity }));
      const order = await request('/api/orders', { attempt, lines });
      // Keep the attempt on navigation and reload so back/retry opens the same order.
      location.assign(order.payment_url || (order.mode === 'mock' && order.status === 'pending'
        ? '/mock/' + order.id : '/pedido/' + order.id));
    } catch (error) {
      message.textContent = error.message;
    } finally {
      busy = false;
      checkout.disabled = total === 0 || total > limit;
    }
  }, region);

  function change(id, quantity) {
    if (busy || (cart.get(id) || 0) === quantity) return;
    if (quantity === 0) cart.delete(id);
    else cart.set(id, quantity);
    attempt = null;
    sessionStorage.removeItem('circuito-attempt');
    sessionStorage.setItem('circuito-cart', JSON.stringify(Object.fromEntries(cart)));
    render(id);
    message.textContent = '';
  }

  function render(edited) {
    rows.replaceChildren();
    total = 0;
    for (const product of catalog) {
      const quantity = cart.get(product.id);
      if (!quantity) continue;
      const row = node('div', null, rows);
      row.className = 'line';
      const label = node('label', product.name + ' ', row);
      const input = node('input', null, label);
      input.type = 'number';
      input.min = 1;
      input.max = 10;
      input.value = quantity;
      input.addEventListener('change', () => {
        if (input.checkValidity() && input.value !== '') change(product.id, input.valueAsNumber);
        else input.value = quantity;
      });
      button('Quitar', () => change(product.id, 0), row);
      if (edited === product.id && document.activeElement === document.body) input.focus();
      total += quantity * product.price;
    }
    summary.textContent = 'Total: ' + money.format(total);
    warning.textContent = total > limit ? 'El carrito supera el máximo de ' + money.format(limit) + '.' : '';
    checkout.disabled = busy || total === 0 || total > limit;
  }
  render();
}

async function receipt(kind, id) {
  const order = await request('/api/orders/' + encodeURIComponent(id));
  node('h1', kind === 'mock' && order.mode === 'mock' ? 'Pago simulado' : 'Estado del pedido');
  node('p', money.format(order.total));
  node('p', 'Referencia: ' + order.id);
  const statuses = {
    pending: 'Pendiente de verificación',
    paid: 'Pedido pagado',
    canceled: 'Pago simulado cancelado',
    unconfirmed: 'Creación del pago sin confirmar'
  };
  node('h2', statuses[order.status]);
  if (order.status === 'unconfirmed') {
    node('p', 'Conserva la referencia y consulta el estado antes de iniciar otro pago.');
  }
  if (order.mode === 'khipu' && new URLSearchParams(location.search).has('abandono')) {
    node('p', 'Saliste del sitio de pago. Aquí se muestra el estado guardado del pedido.');
  }
  if (kind === 'mock' && order.mode === 'mock' && order.status === 'pending') {
    const controls = node('div', null);
    const decide = async (decision) => {
      for (const control of controls.children) control.disabled = true;
      try {
        await request('/api/mock/' + encodeURIComponent(id), decision);
        location.replace('/pedido/' + id);
      } catch (error) {
        message.textContent = error.message;
        for (const control of controls.children) control.disabled = false;
      }
    };
    button('Aprobar pago', () => decide('approve'), controls);
    button('Cancelar pago', () => decide('cancel'), controls);
  } else if (order.status === 'pending' || order.status === 'unconfirmed') {
    button('Actualizar estado', () => location.reload());
    if (order.payment_url) node('a', 'Continuar en Khipu').href = order.payment_url;
  }
  node('a', 'Volver a la tienda').href = '/';
}

const [, kind, id] = location.pathname.split('/');
(id ? receipt(kind, id) : store())
  .catch(error => { message.textContent = error.message; })
  .finally(() => app.setAttribute('aria-busy', 'false'));
