fn main() {
    println!("¡Hola, mundo!");

    let nombre = "Ana";
    let puntos = sumar(10, 5);
    println!("{nombre} tiene {puntos} puntos.");
}

fn sumar(a: i32, b: i32) -> i32 {
    a + b
}
