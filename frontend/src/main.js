// #PASO-13-VUE-ARRANQUE-Y-TEMA
// Punto de entrada del frontend Vue 3 + Vuetify 3.
// Aquí importamos los estilos globales de Vuetify, los iconos Material Design (`@mdi/font`),
// configuramos los temas `dark` y `light` y montamos el componente raíz `App.vue` en `#app`.

import '@mdi/font/css/materialdesignicons.css'
import 'vuetify/styles'
import { createApp } from 'vue'
import { createVuetify } from 'vuetify'
import App from './App.vue'

console.log('[#PASO-13-VUE-ARRANQUE-Y-TEMA] Inicializando Vue 3 + Vuetify 3...')

const vuetify = createVuetify({
  theme: {
    defaultTheme: 'dark',
    themes: {
      dark: {
        dark: true,
        colors: {
          background: '#0f172a',
          surface: '#1e293b',
          'surface-variant': '#334155',
          primary: '#3b82f6',
          secondary: '#64748b',
          success: '#10b981',
          warning: '#f59e0b',
          error: '#ef4444',
          info: '#38bdf8',
        },
      },
      light: {
        dark: false,
        colors: {
          primary: '#2563eb',
          secondary: '#475569',
          success: '#059669',
          warning: '#d97706',
          error: '#dc2626',
        },
      },
    },
  },
})

createApp(App).use(vuetify).mount('#app')
console.log('[#PASO-13-VUE-ARRANQUE-Y-TEMA] Aplicacion Vue montada en #app')
