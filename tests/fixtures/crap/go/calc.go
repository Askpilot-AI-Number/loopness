// Package calc is a fixture of loopness: the CC and the coverage of each function (SC255, SC256).
package calc

func Grade(score int) string {
	if score >= 90 {
		return "A"
	} else if score >= 80 {
		return "B"
	}
	return "C"
}

func Total(items []*int) int {
	price := func(item *int) int {
		if item == nil {
			return 0
		}
		return *item
	}
	sum := 0
	for _, item := range items {
		sum += price(item)
	}
	return sum
}

type Cart struct{}

func (c Cart) Add(ready bool, count int) int {
	for count > 0 && ready {
		count--
	}
	return count
}

func (c Cart) Kind(value int) string {
	switch value {
	case 1:
		return "one"
	case 2:
		return "two"
	default:
		return "many"
	}
}

func Unused(flag bool) int {
	if flag || false {
		return 1
	}
	return 0
}

func Apply(flag bool) int {
	double := func(n int) int { return n * 2 }
	base := 0
	if flag {
		return double(1) + base
	}
	return base
}
