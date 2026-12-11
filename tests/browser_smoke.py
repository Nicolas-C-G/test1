"""Run against a local mock app with Playwright Chromium installed."""
import os
import re
from pathlib import Path

from playwright.sync_api import expect, sync_playwright


base = os.environ.get("SMOKE_BASE_URL", "http://127.0.0.1:3000")
receipts_file = Path(os.environ["SMOKE_RECEIPTS"]) if "SMOKE_RECEIPTS" in os.environ else None
expected_states = ("Pedido pagado", "Pago simulado cancelado")

with sync_playwright() as playwright:
    browser = playwright.chromium.launch()
    if os.environ.get("SMOKE_RECHECK") == "1":
        assert receipts_file is not None
        page = browser.new_page()
        for url, status in zip(receipts_file.read_text().splitlines(), expected_states, strict=True):
            assert url.startswith(base + "/pedido/")
            page.goto(url)
            expect(page.get_by_role("heading", name=status)).to_be_visible()
            print(f"Preserved after restart: {status} {url}")
    else:
        receipts = []
        for decision, status in zip(("Aprobar pago", "Cancelar pago"), expected_states, strict=True):
            page = browser.new_page()
            page.goto(base)
            expect(page.get_by_role("heading", name="Placa ESP32")).to_be_visible()
            expect(page.get_by_role("heading", name="Motor 28BYJ-48 con controlador")).to_be_visible()
            expect(page.get_by_role("heading", name="Juego de cables Dupont")).to_be_visible()
            for amount in ("$3.500", "$2.500", "$1.500"):
                expect(page.get_by_text(amount, exact=True)).to_be_visible()
            checkout = page.get_by_role("button", name="Ir a pagar")
            expect(checkout).to_be_disabled()
            page.get_by_role("button", name="Agregar Placa ESP32").click()
            page.get_by_role("button", name="Agregar Juego de cables Dupont").click()
            expect(page.get_by_text("Total: $5.000", exact=True)).to_be_visible()
            expect(checkout).to_be_enabled()
            quantity = page.get_by_role("spinbutton", name="Juego de cables Dupont")
            quantity.fill("2")
            quantity.press("Tab")
            expect(page.get_by_text("El carrito supera el máximo de $5.000.")).to_be_visible()
            expect(checkout).to_be_disabled()
            page.get_by_role("button", name="Quitar").last.click()
            expect(page.get_by_text("Total: $3.500", exact=True)).to_be_visible()
            checkout.click()
            expect(page.get_by_role("heading", name="Pendiente de verificación")).to_be_visible()
            page.get_by_role("button", name=decision).click()
            expect(page.get_by_role("heading", name=status)).to_be_visible()
            expect(page).to_have_url(re.compile(r"/pedido/[a-f0-9-]{36}$"))
            receipts.append(page.url)
            page.reload()
            expect(page.get_by_role("heading", name=status)).to_be_visible()
            print(f"{status} {page.url}")
            page.goto(base + "/pedido/desconocido")
            expect(page.get_by_text("Pedido no encontrado.")).to_be_visible()
            page.close()
        if receipts_file:
            receipts_file.write_text("\n".join(receipts) + "\n")
    browser.close()
