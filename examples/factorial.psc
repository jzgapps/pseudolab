Funcion f <- Factorial(n)
	Si n <= 1 Entonces
		f <- 1;
	Sino
		f <- n * Factorial(n-1);
	FinSi
FinFuncion

Algoritmo Principal
	Definir n Como Entero;
	Escribir "n:";
	Leer n;
	Escribir "Factorial: ", Factorial(n);
FinAlgoritmo
