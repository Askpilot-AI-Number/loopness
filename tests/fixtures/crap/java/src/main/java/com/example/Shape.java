// A fixture of loopness: a method with no body is not a function, and a lambda in the arguments of
// a call has no name (SC255).
package com.example;

public abstract class Shape {
    abstract double area();

    double twice() {
        return area() > 0 ? 2 * area() : 0;
    }

    void each(java.util.List<Integer> items) {
        items.forEach(item -> System.out.println(item > 0 ? item : 0));
    }
}
