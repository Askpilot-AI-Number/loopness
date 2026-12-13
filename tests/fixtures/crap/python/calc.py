"""A fixture of loopness: the CC and the coverage of each function (SC255, SC256)."""


def grade(score):
    if score >= 90:
        return "A"
    elif score >= 80:
        return "B"
    return "C"


def total(items):
    def price(item):
        return item["price"] if item.get("price") else 0

    return sum(price(item) for item in items if item)


class Cart:
    def add(self, item, count):
        while count > 0 and item:
            count -= 1
        return count

    def kind(self, value):
        match value:
            case 1:
                return "one"
            case 2:
                return "two"
            case _:
                return "many"


double = lambda n: n * 2 if n else 0  # noqa: E731


def unused(flag):
    if flag:
        return 1
    return 0
