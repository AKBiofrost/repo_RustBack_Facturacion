<template>
  <v-app>
    <v-app-bar elevation="2" border="b">
      <v-app-bar-title>
        <div class="d-flex align-center ga-2">
          <v-icon color="primary" icon="mdi-storefront-outline" />
          <span class="font-weight-bold">Tienda Tech</span>
          <v-chip size="x-small" color="primary" variant="tonal" class="d-none d-sm-inline-flex">
            Rust + Axum + Vuetify 3
          </v-chip>
        </div>
      </v-app-bar-title>

      <v-tabs v-model="activeTab" color="primary" align-tabs="center">
        <v-tab value="store" prepend-icon="mdi-shopping-outline">Tienda</v-tab>
        <v-tab value="orders" prepend-icon="mdi-receipt-text-outline">
          Órdenes
          <v-badge v-if="orders.length" :content="orders.length" color="primary" inline class="ml-1" />
        </v-tab>
        <v-tab value="invoices" prepend-icon="mdi-file-pdf-box">
          Facturas
          <v-badge v-if="invoices.length" :content="invoices.length" color="success" inline class="ml-1" />
        </v-tab>
      </v-tabs>

      <template #append>
        <v-btn
          icon
          variant="text"
          :title="isDark ? 'Cambiar a tema claro' : 'Cambiar a tema oscuro'"
          @click="toggleTheme"
        >
          <v-icon :icon="isDark ? 'mdi-weather-sunny' : 'mdi-weather-night'" />
        </v-btn>
      </template>
    </v-app-bar>

    <v-main>
      <v-container class="py-6" style="max-width: 1280px">
        <v-window v-model="activeTab">
          <!-- TAB 1: TIENDA Y CHECKOUT -->
          <v-window-item value="store">
            <v-row>
              <v-col cols="12" lg="8">
                <div class="d-flex flex-wrap align-center justify-space-between ga-3 mb-4">
                  <div>
                    <h2 class="text-h5 font-weight-bold">Catálogo de Productos</h2>
                    <p class="text-body-2 text-medium-emphasis">
                      Selecciona productos para crear una orden y probar la pasarela HMAC
                    </p>
                  </div>
                  <div class="d-flex ga-2 align-center">
                    <v-text-field
                      v-model="search"
                      density="compact"
                      variant="outlined"
                      hide-details
                      clearable
                      placeholder="Buscar producto o SKU..."
                      prepend-inner-icon="mdi-magnify"
                      style="min-width: 220px"
                    />
                    <v-btn
                      color="primary"
                      variant="tonal"
                      prepend-icon="mdi-plus"
                      @click="newProductDialog = true"
                    >
                      Nuevo
                    </v-btn>
                    <v-btn
                      icon="mdi-refresh"
                      variant="text"
                      :loading="loadingProducts"
                      @click="loadProducts"
                    />
                  </div>
                </div>

                <v-row v-if="filteredProducts.length">
                  <v-col
                    v-for="product in filteredProducts"
                    :key="product.id"
                    cols="12"
                    sm="6"
                    md="4"
                  >
                    <v-card class="h-100 d-flex flex-column justify-space-between" border rounded="lg">
                      <v-card-item>
                        <template #subtitle>
                          <span class="font-weight-medium text-caption">{{ product.sku }}</span>
                        </template>
                        <v-card-title class="text-wrap text-subtitle-1 font-weight-bold">
                          {{ product.name }}
                        </v-card-title>
                      </v-card-item>

                      <v-card-text class="pt-0 text-body-2 text-medium-emphasis">
                        {{ product.description }}
                      </v-card-text>

                      <v-card-actions class="flex-column align-stretch pa-4 pt-0 ga-2">
                        <div class="d-flex justify-space-between align-center">
                          <span class="text-h6 font-weight-bold text-primary">
                            {{ formatMoney(product.price_cents, product.currency) }}
                          </span>
                          <v-chip
                            size="small"
                            :color="product.stock > 0 ? 'success' : 'error'"
                            variant="tonal"
                          >
                            Stock: {{ product.stock }}
                          </v-chip>
                        </div>
                        <v-btn
                          block
                          color="primary"
                          variant="flat"
                          prepend-icon="mdi-cart-plus"
                          :disabled="product.stock <= 0"
                          @click="addToCart(product)"
                        >
                          {{ product.stock <= 0 ? 'Agotado' : 'Agregar al carrito' }}
                        </v-btn>
                      </v-card-actions>
                    </v-card>
                  </v-col>
                </v-row>

                <v-alert v-else type="info" variant="tonal" class="mt-2">
                  No se encontraron productos que coincidan con tu búsqueda.
                </v-alert>
              </v-col>

              <!-- CARRITO Y CHECKOUT -->
              <v-col cols="12" lg="4">
                <v-card border rounded="lg" class="position-sticky" style="top: 84px">
                  <v-card-title class="d-flex align-center justify-space-between">
                    <span class="d-flex align-center ga-2">
                      <v-icon icon="mdi-cart-outline" color="primary" />
                      Carrito y Checkout
                    </span>
                    <v-btn
                      v-if="cartItems.length"
                      size="x-small"
                      variant="text"
                      color="error"
                      @click="clearCart"
                    >
                      Vaciar
                    </v-btn>
                  </v-card-title>

                  <v-divider />

                  <v-card-text>
                    <v-list v-if="cartItems.length" density="compact" class="bg-transparent pa-0 mb-3">
                      <v-list-item
                        v-for="item in cartItems"
                        :key="item.product.id"
                        class="px-0 py-1"
                      >
                        <v-list-item-title class="text-body-2 font-weight-medium">
                          {{ item.product.name }}
                        </v-list-item-title>
                        <v-list-item-subtitle class="text-caption">
                          {{ formatMoney(item.product.price_cents, item.product.currency) }} c/u
                        </v-list-item-subtitle>

                        <template #append>
                          <div class="d-flex align-center ga-1">
                            <v-btn
                              icon="mdi-minus"
                              size="x-small"
                              variant="tonal"
                              @click="updateCartQty(item.product.id, -1)"
                            />
                            <span class="px-2 font-weight-bold text-body-2">{{ item.quantity }}</span>
                            <v-btn
                              icon="mdi-plus"
                              size="x-small"
                              variant="tonal"
                              @click="updateCartQty(item.product.id, 1)"
                            />
                          </div>
                        </template>
                      </v-list-item>
                    </v-list>

                    <div v-else class="text-center py-6 text-medium-emphasis">
                      <v-icon icon="mdi-cart-off" size="36" class="mb-2" />
                      <div class="text-body-2">Tu carrito está vacío</div>
                    </div>

                    <v-divider class="my-3" />

                    <div class="d-flex flex-column ga-1 text-body-2">
                      <div class="d-flex justify-space-between">
                        <span class="text-medium-emphasis">Subtotal</span>
                        <strong>{{ formatMoney(cartTotals.subtotal) }}</strong>
                      </div>
                      <div class="d-flex justify-space-between">
                        <span class="text-medium-emphasis">IVA estimado (16%)</span>
                        <strong>{{ formatMoney(cartTotals.tax) }}</strong>
                      </div>
                      <div class="d-flex justify-space-between text-subtitle-1 font-weight-bold text-primary mt-1">
                        <span>Total</span>
                        <span>{{ formatMoney(cartTotals.total) }}</span>
                      </div>
                    </div>

                    <v-divider class="my-4" />

                    <v-form ref="checkoutFormRef" @submit.prevent="submitOrder">
                      <div class="text-subtitle-2 font-weight-bold mb-3">Datos de Facturación</div>
                      <v-text-field
                        v-model="customer.name"
                        label="Nombre / Razón Social"
                        placeholder="Ej. María López"
                        variant="outlined"
                        density="compact"
                        prepend-inner-icon="mdi-account-outline"
                        :rules="[v => !!v?.trim() || 'Requerido']"
                        class="mb-2"
                      />
                      <v-text-field
                        v-model="customer.email"
                        label="Correo electrónico"
                        placeholder="maria@empresa.com"
                        type="email"
                        variant="outlined"
                        density="compact"
                        prepend-inner-icon="mdi-email-outline"
                        :rules="[v => !!v?.trim() || 'Requerido']"
                        class="mb-2"
                      />
                      <v-text-field
                        v-model="customer.taxId"
                        label="ID Fiscal (RFC / NIF / RUT)"
                        placeholder="LOM910203ABC"
                        variant="outlined"
                        density="compact"
                        prepend-inner-icon="mdi-card-account-details-outline"
                        :rules="[v => !!v?.trim() || 'Requerido']"
                        class="mb-3"
                      />

                      <v-btn
                        type="submit"
                        block
                        size="large"
                        color="primary"
                        variant="flat"
                        prepend-icon="mdi-credit-card-outline"
                        :loading="submittingOrder"
                        :disabled="!cartItems.length"
                      >
                        Crear Orden y Pagar
                      </v-btn>
                    </v-form>
                  </v-card-text>
                </v-card>
              </v-col>
            </v-row>
          </v-window-item>

          <!-- TAB 2: ÓRDENES Y WEBHOOKS -->
          <v-window-item value="orders">
            <div class="d-flex justify-space-between align-center mb-4">
              <div>
                <h2 class="text-h5 font-weight-bold">Órdenes y Pasarela de Pago</h2>
                <p class="text-body-2 text-medium-emphasis">
                  Simula webhooks HMAC-SHA256, reembolsos e idempotencia por orden
                </p>
              </div>
              <v-btn
                color="primary"
                variant="tonal"
                prepend-icon="mdi-refresh"
                :loading="loadingOrders"
                @click="loadOrders"
              >
                Recargar
              </v-btn>
            </div>

            <div v-if="orders.length" class="d-flex flex-column ga-4">
              <v-card
                v-for="detail in orders"
                :key="detail.order.id"
                border
                rounded="lg"
              >
                <v-card-text>
                  <div class="d-flex flex-wrap justify-space-between align-start ga-3">
                    <div>
                      <div class="d-flex align-center ga-2 flex-wrap">
                        <span class="text-subtitle-1 font-weight-bold">
                          Orden {{ detail.order.id.slice(0, 8) }}...
                        </span>
                        <v-chip
                          size="small"
                          :color="orderStatusColor(detail.order.status)"
                          variant="flat"
                          class="text-uppercase font-weight-bold"
                        >
                          {{ detail.order.status }}
                        </v-chip>
                      </div>
                      <div class="text-body-2 text-medium-emphasis mt-1">
                        {{ detail.order.customer_name }} &bull; {{ detail.order.customer_email }} &bull;
                        ID Fiscal: <strong>{{ detail.order.customer_tax_id }}</strong>
                      </div>
                      <div class="text-caption text-medium-emphasis">
                        Creada: {{ formatDate(detail.order.created_at) }}
                      </div>
                    </div>

                    <div class="text-right">
                      <div class="text-h6 font-weight-bold text-primary">
                        {{ formatMoney(detail.order.total_cents, detail.order.currency) }}
                      </div>
                      <div class="text-caption text-medium-emphasis">
                        Subtotal {{ formatMoney(detail.order.subtotal_cents, detail.order.currency) }} +
                        IVA {{ formatMoney(detail.order.tax_cents, detail.order.currency) }}
                      </div>
                    </div>
                  </div>

                  <v-chip-group class="mt-3">
                    <v-chip
                      v-for="item in detail.items"
                      :key="item.id"
                      size="small"
                      variant="tonal"
                    >
                      {{ item.quantity }}x {{ item.product_name }} ({{ formatMoney(item.line_total_cents, detail.order.currency) }})
                    </v-chip>
                  </v-chip-group>

                  <div v-if="detail.order.status === 'pending'" class="d-flex flex-wrap ga-2 mt-3">
                    <v-btn
                      color="success"
                      size="small"
                      prepend-icon="mdi-check-circle-outline"
                      @click="simulateWebhook(detail.order.id, 'succeeded')"
                    >
                      Simular Pago Exitoso
                    </v-btn>
                    <v-btn
                      color="error"
                      size="small"
                      variant="tonal"
                      prepend-icon="mdi-close-circle-outline"
                      @click="simulateWebhook(detail.order.id, 'failed')"
                    >
                      Simular Pago Fallido
                    </v-btn>
                  </div>

                  <v-sheet
                    v-if="detail.invoice"
                    rounded="md"
                    color="surface-variant"
                    class="pa-3 mt-3 d-flex flex-wrap justify-space-between align-center ga-3"
                  >
                    <div>
                      <div class="d-flex align-center ga-2">
                        <strong>Factura {{ detail.invoice.invoice_number }}</strong>
                        <v-chip
                          size="x-small"
                          :color="detail.invoice.status === 'issued' ? 'success' : 'error'"
                          variant="flat"
                          class="text-uppercase"
                        >
                          {{ detail.invoice.status }}
                        </v-chip>
                      </div>
                      <div class="text-caption text-medium-emphasis">
                        Ref. Pasarela: {{ detail.invoice.payment_reference }}
                      </div>
                    </div>

                    <div class="d-flex flex-wrap ga-2">
                      <v-btn
                        color="primary"
                        size="small"
                        prepend-icon="mdi-file-pdf-box"
                        :href="`/api/invoices/${detail.invoice.id}/pdf`"
                        target="_blank"
                      >
                        Descargar PDF
                      </v-btn>
                      <v-btn
                        size="small"
                        variant="tonal"
                        prepend-icon="mdi-code-json"
                        @click="openInvoiceJson(detail.invoice.id)"
                      >
                        Ver JSON
                      </v-btn>
                      <v-btn
                        v-if="detail.invoice.status === 'issued'"
                        color="warning"
                        size="small"
                        variant="tonal"
                        prepend-icon="mdi-cash-refund"
                        @click="simulateWebhook(detail.order.id, 'refunded')"
                      >
                        Reembolsar y Anular
                      </v-btn>
                    </div>
                  </v-sheet>
                </v-card-text>
              </v-card>
            </div>

            <v-alert v-else type="info" variant="tonal">
              Aún no hay órdenes registradas. Crea una desde la pestaña <strong>Tienda</strong>.
            </v-alert>
          </v-window-item>

          <!-- TAB 3: FACTURAS -->
          <v-window-item value="invoices">
            <div class="d-flex justify-space-between align-center mb-4">
              <div>
                <h2 class="text-h5 font-weight-bold">Facturas Emitidas</h2>
                <p class="text-body-2 text-medium-emphasis">
                  Historial de comprobantes generados por la pasarela de pago
                </p>
              </div>
              <v-btn
                color="primary"
                variant="tonal"
                prepend-icon="mdi-refresh"
                :loading="loadingInvoices"
                @click="loadInvoices"
              >
                Actualizar
              </v-btn>
            </div>

            <v-card border rounded="lg">
              <v-data-table
                :headers="invoiceHeaders"
                :items="invoices"
                :loading="loadingInvoices"
                no-data-text="No hay facturas emitidas todavía"
              >
                <template #item.invoice_number="{ item }">
                  <span class="font-weight-bold">{{ item.invoice_number }}</span>
                </template>
                <template #item.total_cents="{ item }">
                  <span class="font-weight-bold text-primary">
                    {{ formatMoney(item.total_cents, item.currency) }}
                  </span>
                </template>
                <template #item.status="{ item }">
                  <v-chip
                    size="small"
                    :color="item.status === 'issued' ? 'success' : 'error'"
                    variant="tonal"
                    class="text-uppercase font-weight-bold"
                  >
                    {{ item.status }}
                  </v-chip>
                </template>
                <template #item.issued_at="{ item }">
                  {{ formatDate(item.issued_at) }}
                </template>
                <template #item.actions="{ item }">
                  <div class="d-flex ga-2">
                    <v-btn
                      size="small"
                      color="primary"
                      variant="tonal"
                      prepend-icon="mdi-download"
                      :href="`/api/invoices/${item.id}/pdf`"
                      target="_blank"
                    >
                      PDF
                    </v-btn>
                    <v-btn
                      size="small"
                      variant="text"
                      icon="mdi-code-json"
                      @click="openInvoiceJson(item.id)"
                    />
                  </div>
                </template>
              </v-data-table>
            </v-card>
          </v-window-item>
        </v-window>
      </v-container>
    </v-main>

    <!-- DIALOG: PASARELA DE PAGO SIMULADA -->
    <v-dialog v-model="gatewayDialog.open" max-width="600">
      <v-card rounded="lg" border>
        <v-card-title class="d-flex justify-space-between align-center">
          <span class="d-flex align-center ga-2">
            <v-icon icon="mdi-shield-lock-outline" color="primary" />
            Pasarela de Pago Simulada (HMAC-SHA256)
          </span>
          <v-btn icon="mdi-close" variant="text" @click="gatewayDialog.open = false" />
        </v-card-title>
        <v-divider />

        <v-card-text v-if="gatewayDialog.orderDetail">
          <v-list density="compact" class="bg-transparent">
            <v-list-item title="Orden ID" :subtitle="gatewayDialog.orderDetail.order.id" />
            <v-list-item
              title="Sesión de Pasarela"
              :subtitle="gatewayDialog.session?.payment_session_id"
            />
            <v-list-item
              title="Cliente"
              :subtitle="`${gatewayDialog.orderDetail.order.customer_name} (${gatewayDialog.orderDetail.order.customer_tax_id})`"
            />
          </v-list>

          <v-alert type="info" variant="tonal" class="my-3">
            Total a cobrar:
            <strong class="text-h6 ml-1">
              {{
                formatMoney(
                  gatewayDialog.orderDetail.order.total_cents,
                  gatewayDialog.orderDetail.order.currency
                )
              }}
            </strong>
          </v-alert>

          <div class="d-flex flex-wrap ga-2 mb-3">
            <v-btn
              color="success"
              prepend-icon="mdi-check-decagram"
              :loading="simulatingPayment"
              @click="simulateWebhook(gatewayDialog.orderDetail.order.id, 'succeeded')"
            >
              Aprobar Pago (payment.succeeded)
            </v-btn>
            <v-btn
              color="error"
              variant="tonal"
              prepend-icon="mdi-cancel"
              :loading="simulatingPayment"
              @click="simulateWebhook(gatewayDialog.orderDetail.order.id, 'failed')"
            >
              Rechazar Pago (payment.failed)
            </v-btn>
          </div>

          <v-card v-if="gatewayDialog.lastResponse" variant="outlined" class="pa-3">
            <div class="text-caption">
              <div><strong>Firma HMAC:</strong> <code>{{ gatewayDialog.lastResponse.sent_signature }}</code></div>
              <div><strong>Event ID:</strong> <code>{{ gatewayDialog.lastResponse.webhook_payload.event_id }}</code></div>
              <div><strong>Estado Orden:</strong> {{ gatewayDialog.lastResponse.result.order_status }}</div>
              <div>
                <strong>Idempotencia (already_processed):</strong>
                <v-chip
                  size="x-small"
                  :color="gatewayDialog.lastResponse.result.already_processed ? 'warning' : 'success'"
                  class="ml-1"
                >
                  {{ gatewayDialog.lastResponse.result.already_processed }}
                </v-chip>
              </div>
            </div>

            <div v-if="gatewayDialog.lastResponse.result.invoice" class="d-flex flex-wrap ga-2 mt-3">
              <v-btn
                color="primary"
                size="small"
                prepend-icon="mdi-file-pdf-box"
                :href="`/api/invoices/${gatewayDialog.lastResponse.result.invoice.id}/pdf`"
                target="_blank"
              >
                Descargar PDF ({{ gatewayDialog.lastResponse.result.invoice.invoice_number }})
              </v-btn>
              <v-btn
                color="warning"
                size="small"
                variant="tonal"
                prepend-icon="mdi-replay"
                :loading="simulatingPayment"
                @click="
                  simulateWebhook(
                    gatewayDialog.orderDetail.order.id,
                    'succeeded',
                    gatewayDialog.lastResponse.webhook_payload.event_id
                  )
                "
              >
                Reenviar Webhook (Idempotencia)
              </v-btn>
            </div>
          </v-card>
        </v-card-text>
      </v-card>
    </v-dialog>

    <!-- DIALOG: NUEVO PRODUCTO -->
    <v-dialog v-model="newProductDialog" max-width="480">
      <v-card rounded="lg" border>
        <v-card-title>Registrar Nuevo Producto</v-card-title>
        <v-divider />
        <v-form @submit.prevent="createProduct">
          <v-card-text class="d-flex flex-column ga-2">
            <v-text-field v-model="newProduct.sku" label="SKU" variant="outlined" density="compact" required />
            <v-text-field v-model="newProduct.name" label="Nombre" variant="outlined" density="compact" required />
            <v-textarea
              v-model="newProduct.description"
              label="Descripción"
              variant="outlined"
              density="compact"
              rows="2"
              required
            />
            <v-row>
              <v-col cols="6">
                <v-text-field
                  v-model.number="newProduct.priceDollars"
                  label="Precio (USD)"
                  type="number"
                  step="0.01"
                  min="0"
                  variant="outlined"
                  density="compact"
                  required
                />
              </v-col>
              <v-col cols="6">
                <v-text-field
                  v-model.number="newProduct.stock"
                  label="Stock inicial"
                  type="number"
                  min="0"
                  variant="outlined"
                  density="compact"
                  required
                />
              </v-col>
            </v-row>
          </v-card-text>
          <v-card-actions class="px-4 pb-4">
            <v-spacer />
            <v-btn variant="text" @click="newProductDialog = false">Cancelar</v-btn>
            <v-btn type="submit" color="primary" variant="flat" :loading="creatingProduct">
              Guardar Producto
            </v-btn>
          </v-card-actions>
        </v-form>
      </v-card>
    </v-dialog>

    <!-- DIALOG: VISOR JSON DE FACTURA -->
    <v-dialog v-model="jsonDialog.open" max-width="640">
      <v-card rounded="lg" border>
        <v-card-title class="d-flex justify-space-between align-center">
          <span>Detalle JSON de Factura</span>
          <v-btn icon="mdi-close" variant="text" @click="jsonDialog.open = false" />
        </v-card-title>
        <v-divider />
        <v-card-text>
          <pre class="text-caption overflow-x-auto pa-3 rounded bg-background">{{ jsonDialog.content }}</pre>
        </v-card-text>
      </v-card>
    </v-dialog>

    <v-snackbar v-model="snackbar.show" :color="snackbar.color" timeout="4000" location="bottom right">
      {{ snackbar.message }}
    </v-snackbar>
  </v-app>
</template>

<script setup>
// #PASO-15-VUE-CATALOGO-Y-CARRITO
// #CONCEPTO-REACTIVIDAD-VUE
// En Vue 3 `<script setup>`, usamos:
// - `ref(...)` para valores primitivos o listas que cambian por completo (`products`, `orders`, `activeTab`).
// - `reactive(...)` para objetos o Maps (`cart`, `customer`, `gatewayDialog`, `snackbar`).
// - `computed(...)` para valores derivados automáticos (`filteredProducts`, `cartTotals`).
// - `watch(...)` y `onMounted(...)` para reaccionar al cambio de pestañas y carga inicial.

import { computed, onMounted, reactive, ref, watch } from 'vue'
import { useTheme } from 'vuetify'
import { apiRequest, formatDate, formatMoney } from './api'

const theme = useTheme()
const isDark = computed(() => theme.global.current.value.dark)
const toggleTheme = () => {
  theme.global.name.value = isDark.value ? 'light' : 'dark'
  console.log('[#PASO-13-VUE-ARRANQUE-Y-TEMA] Tema cambiado a:', theme.global.name.value)
}

const activeTab = ref('store')
const search = ref('')
const products = ref([])
const orders = ref([])
const invoices = ref([])
const cart = reactive(new Map())

const loadingProducts = ref(false)
const loadingOrders = ref(false)
const loadingInvoices = ref(false)
const submittingOrder = ref(false)
const simulatingPayment = ref(false)
const creatingProduct = ref(false)

const checkoutFormRef = ref(null)
const customer = reactive({
  name: '',
  email: '',
  taxId: '',
})

const newProductDialog = ref(false)
const newProduct = reactive({
  sku: '',
  name: '',
  description: '',
  priceDollars: 49.99,
  stock: 10,
})

const gatewayDialog = reactive({
  open: false,
  orderDetail: null,
  session: null,
  lastResponse: null,
})

const jsonDialog = reactive({
  open: false,
  content: '',
})

const snackbar = reactive({
  show: false,
  message: '',
  color: 'success',
})

const invoiceHeaders = [
  { title: 'Número', key: 'invoice_number' },
  { title: 'Cliente', key: 'customer_name' },
  { title: 'ID Fiscal', key: 'customer_tax_id' },
  { title: 'Total', key: 'total_cents' },
  { title: 'Estado', key: 'status' },
  { title: 'Emitida', key: 'issued_at' },
  { title: 'Acciones', key: 'actions', sortable: false },
]

function notify(message, color = 'success') {
  snackbar.message = message
  snackbar.color = color
  snackbar.show = true
}

const filteredProducts = computed(() => {
  const q = (search.value || '').trim().toLowerCase()
  if (!q) return products.value
  return products.value.filter(
    (p) =>
      p.name.toLowerCase().includes(q) ||
      p.sku.toLowerCase().includes(q) ||
      p.description.toLowerCase().includes(q)
  )
})

const cartItems = computed(() => {
  const list = []
  for (const [productId, quantity] of cart.entries()) {
    const product = products.value.find((p) => p.id === productId)
    if (product) list.push({ product, quantity })
  }
  return list
})

// #PASO-15-VUE-CATALOGO-Y-CARRITO: calcula subtotal, IVA (16%) y total en centavos igual que Rust (`src/tax.rs`).
const cartTotals = computed(() => {
  const subtotal = cartItems.value.reduce(
    (acc, item) => acc + item.product.price_cents * item.quantity,
    0
  )
  const tax = Math.floor((subtotal * 1600 + 5000) / 10000)
  return { subtotal, tax, total: subtotal + tax }
})

function addToCart(product) {
  const current = cart.get(product.id) || 0
  if (current >= product.stock) {
    notify(`Stock máximo alcanzado para ${product.name}`, 'warning')
    return
  }
  cart.set(product.id, current + 1)
  console.log('[#PASO-15-VUE-CATALOGO-Y-CARRITO] Producto agregado:', product.sku, 'cantidad:', current + 1)
}

function updateCartQty(productId, delta) {
  const current = cart.get(productId) || 0
  const next = current + delta
  if (next <= 0) {
    cart.delete(productId)
    console.log('[#PASO-15-VUE-CATALOGO-Y-CARRITO] Producto eliminado del carrito:', productId)
    return
  }
  const product = products.value.find((p) => p.id === productId)
  if (product && next > product.stock) {
    notify(`Stock máximo alcanzado para ${product.name}`, 'warning')
    return
  }
  cart.set(productId, next)
  console.log('[#PASO-15-VUE-CATALOGO-Y-CARRITO] Cantidad actualizada:', productId, '->', next)
}

function clearCart() {
  cart.clear()
}

function orderStatusColor(status) {
  switch (status) {
    case 'paid':
      return 'success'
    case 'pending':
      return 'warning'
    case 'failed':
      return 'error'
    case 'refunded':
      return 'info'
    default:
      return 'secondary'
  }
}

async function loadProducts() {
  loadingProducts.value = true
  try {
    products.value = await apiRequest('/api/products')
  } catch (err) {
    notify(err.message, 'error')
  } finally {
    loadingProducts.value = false
  }
}

async function loadOrders() {
  loadingOrders.value = true
  try {
    orders.value = await apiRequest('/api/orders')
  } catch (err) {
    notify(err.message, 'error')
  } finally {
    loadingOrders.value = false
  }
}

async function loadInvoices() {
  loadingInvoices.value = true
  try {
    invoices.value = await apiRequest('/api/invoices')
  } catch (err) {
    notify(err.message, 'error')
  } finally {
    loadingInvoices.value = false
  }
}

// #PASO-16-VUE-CHECKOUT-Y-PASARELA
// Paso 1: valida el formulario Vuetify y crea la orden en Rust (`POST /api/orders`).
// Paso 2: solicita la sesión de pago en la pasarela (`POST /api/orders/{id}/checkout`).
// Paso 3: limpia el carrito, abre el diálogo de pasarela simulada y refresca catálogo/órdenes.
async function submitOrder() {
  const validation = await checkoutFormRef.value?.validate()
  if (!validation?.valid) return
  if (!cartItems.value.length) {
    notify('Agrega al menos un producto al carrito', 'warning')
    return
  }

  submittingOrder.value = true
  console.log('[#PASO-16-VUE-CHECKOUT-Y-PASARELA] Enviando nueva orden al backend...')
  try {
    const orderDetail = await apiRequest('/api/orders', {
      method: 'POST',
      body: JSON.stringify({
        customer_name: customer.name.trim(),
        customer_email: customer.email.trim(),
        customer_tax_id: customer.taxId.trim(),
        items: cartItems.value.map((i) => ({
          product_id: i.product.id,
          quantity: i.quantity,
        })),
      }),
    })
    console.log('[#PASO-16-VUE-CHECKOUT-Y-PASARELA] Orden creada:', orderDetail.order.id)

    const session = await apiRequest(`/api/orders/${orderDetail.order.id}/checkout`, {
      method: 'POST',
    })
    console.log('[#PASO-16-VUE-CHECKOUT-Y-PASARELA] Sesion de pago lista:', session.payment_session_id)

    cart.clear()
    gatewayDialog.orderDetail = orderDetail
    gatewayDialog.session = session
    gatewayDialog.lastResponse = null
    gatewayDialog.open = true

    await Promise.all([loadProducts(), loadOrders()])
  } catch (err) {
    notify(err.message, 'error')
  } finally {
    submittingOrder.value = false
  }
}

// #PASO-16-VUE-CHECKOUT-Y-PASARELA
// Simula la respuesta de la pasarela (`succeeded`, `failed` o `refunded`).
// Si se pasa `reuseEventId`, reenvía el mismo ID para probar la idempotencia del backend.
async function simulateWebhook(orderId, outcome, reuseEventId = null) {
  simulatingPayment.value = true
  console.log('[#PASO-16-VUE-CHECKOUT-Y-PASARELA] Simulando webhook:', {
    orderId,
    outcome,
    reuseEventId,
  })
  try {
    const res = await apiRequest('/api/gateway/simulate', {
      method: 'POST',
      body: JSON.stringify({
        order_id: orderId,
        outcome,
        event_id: reuseEventId,
      }),
    })
    console.log('[#PASO-16-VUE-CHECKOUT-Y-PASARELA] Respuesta webhook:', {
      event_id: res.webhook_payload.event_id,
      already_processed: res.result.already_processed,
      order_status: res.result.order_status,
      invoice_number: res.result.invoice?.invoice_number || null,
    })

    if (gatewayDialog.open && gatewayDialog.orderDetail?.order.id === orderId) {
      gatewayDialog.lastResponse = res
    }

    notify(
      res.result.already_processed
        ? 'Webhook duplicado ignorado por idempotencia'
        : `Evento ${res.webhook_payload.event_type} procesado correctamente`,
      res.result.already_processed ? 'warning' : 'success'
    )

    await Promise.all([loadProducts(), loadOrders(), loadInvoices()])
  } catch (err) {
    notify(err.message, 'error')
  } finally {
    simulatingPayment.value = false
  }
}

async function createProduct() {
  creatingProduct.value = true
  try {
    await apiRequest('/api/products', {
      method: 'POST',
      body: JSON.stringify({
        sku: newProduct.sku.trim(),
        name: newProduct.name.trim(),
        description: newProduct.description.trim(),
        price_cents: Math.round(Number(newProduct.priceDollars) * 100),
        stock: Number(newProduct.stock),
        currency: 'USD',
      }),
    })
    newProductDialog.value = false
    newProduct.sku = ''
    newProduct.name = ''
    newProduct.description = ''
    notify('Producto creado en el catálogo')
    await loadProducts()
  } catch (err) {
    notify(err.message, 'error')
  } finally {
    creatingProduct.value = false
  }
}

// #PASO-17-VUE-ORDENES-Y-FACTURAS: carga el JSON detallado de una factura para mostrarlo en el visor.
async function openInvoiceJson(invoiceId) {
  console.log('[#PASO-17-VUE-ORDENES-Y-FACTURAS] Cargando JSON de factura:', invoiceId)
  try {
    const detail = await apiRequest(`/api/invoices/${invoiceId}`)
    jsonDialog.content = JSON.stringify(detail, null, 2)
    jsonDialog.open = true
  } catch (err) {
    notify(err.message, 'error')
  }
}

watch(activeTab, (tab) => {
  console.log('[#PASO-17-VUE-ORDENES-Y-FACTURAS] Cambio a pestana:', tab)
  if (tab === 'orders') loadOrders()
  if (tab === 'invoices') loadInvoices()
})

onMounted(() => {
  console.log('[#PASO-15-VUE-CATALOGO-Y-CARRITO] Componente montado; cargando datos iniciales...')
  loadProducts()
  loadOrders()
  loadInvoices()
})
</script>
