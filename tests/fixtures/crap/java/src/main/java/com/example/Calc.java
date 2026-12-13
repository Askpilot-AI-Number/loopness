// A fixture of loopness: the CC and the coverage of each function (SC255, SC256).
package com.example;

import java.util.List;
import java.util.function.Function;

public class Calc {
    public static String grade(int score) {
        if (score >= 90) {
            return "A";
        } else if (score >= 80) {
            return "B";
        }
        return "C";
    }

    public static int total(List<Integer> items) {
        Function<Integer, Integer> price = item -> item == null ? 0 : item;
        int sum = 0;
        for (Integer item : items) {
            if (item != null) {
                sum += price.apply(item);
            }
        }
        return sum;
    }

    public int add(boolean ready, int count) {
        while (count > 0 && ready) {
            count--;
        }
        return count;
    }

    public String kind(int value) {
        switch (value) {
            case 1:
                return "one";
            case 2:
                return "two";
            default:
                return "many";
        }
    }

    public static int unused(boolean flag) {
        return flag || false ? 1 : 0;
    }
}
