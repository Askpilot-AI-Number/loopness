import pytest

from app.orders import order_total


def test_an_order_with_2_items():
    assert order_total([(100, 2), (250, 1)]) == 450


def test_an_empty_order():
    assert order_total([]) == 0


def test_a_negative_quantity():
    with pytest.raises(ValueError):
        order_total([(100, -1)])
