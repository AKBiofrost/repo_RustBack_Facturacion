// #PASO-14-VUE-CLIENTE-HTTP
// Cliente HTTP reutilizable para comunicarse con el backend Axum (`/api/...`)
// y utilidades de formato de moneda (centavos -> dólares) y fechas.

export async function apiRequest(path, options = {}) {
  const method = options.method || 'GET'
  console.log(`[#PASO-14-VUE-CLIENTE-HTTP] -> ${method} ${path}`)

  const res = await fetch(path, {
    headers: { 'Content-Type': 'application/json', ...(options.headers || {}) },
    ...options,
  })

  const text = await res.text()
  let data = null
  try {
    data = text ? JSON.parse(text) : null
  } catch {
    data = text
  }

  if (!res.ok) {
    console.warn(`[#PASO-14-VUE-CLIENTE-HTTP] <- ERROR ${res.status} en ${method} ${path}:`, data)
    throw new Error(data?.error || `Error HTTP ${res.status}`)
  }

  console.log(`[#PASO-14-VUE-CLIENTE-HTTP] <- OK ${res.status} en ${method} ${path}`)
  return data
}

// #CONCEPTO-ARITMETICA-CENTAVOS: el backend siempre devuelve precios en centavos (`i64`).
export function formatMoney(cents, currency = 'USD') {
  const value = (Number(cents || 0) / 100).toFixed(2)
  return `$${value} ${currency}`
}

export function formatDate(iso) {
  if (!iso) return ''
  return new Date(iso).toLocaleString('es-ES', {
    dateStyle: 'medium',
    timeStyle: 'short',
  })
}
