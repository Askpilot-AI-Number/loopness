"""The orders of the api service."""


def order_total(items):
    """The total of the items of an order: each item is (price in cents, quantity)."""
    total = 0
    for price, quantity in items:
        if quantity < 0:
            raise ValueError("a quantity is 0 or more")
        total += price * quantity
    return total
