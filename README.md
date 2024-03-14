# workflow-pilot

A high-performance framework for managing concurrent Rust operations, route dispatch, system resource caching, and distributed data streaming.

Workflow-pilot is a robust framework built in Rust designed for high-throughput, concurrent processing and resilient operation management. It provides the foundation for complex workflows involving asynchronous execution, fine-grained control over system resources, distributed data flows via messaging, and dynamic rule-based decision making.

## Features

*   **Concurrent Operation Management:** Provides a solid structure for handling complex tasks across multiple threads efficiently.
*   **Distributed Data Streaming:** Implements Kafka-based producers and managers for high-performance, reliable data delivery across distributed systems.
*   **System Resource Caching:** Features mechanisms for caching sensitive data and system resource usage to minimize latency and prevent contention.
*   **Dynamic Route Dispatch:** Manages complex routing logic based on defined properties and rules (`workflow.yaml`), allowing dynamic dispatch of operations.
*   **Conflict and Property Checking:** Core components for enforcing complex rules and conflict resolution strategies essential for deterministic workflow execution.
*   **API and Session Management:** Exposes robust APIs for managing session states, OAuth tokens, and initiating route requests.
*   **Modular Networking:** Dedicated modules for interacting with external services, including Kafka producers and LLM client carriers.

## Setup

Workflow-pilot utilizes Docker Compose to manage the development and operational environment, simplifying the setup of required services for distributed streaming and resource management.

### Prerequisites

*   Rust (stable)
*   Docker (for environment setup)

### Installation Steps

1.  **Clone the repository:**
    ```bash
    git clone https://github.com/joshyzhangy198/workflow-pilot.git
    cd workflow-pilot
    ```

2.  **Configure Environment:**
    A `docker-compose.yml` file is included for setting up the containerized environment.

    ```bash
    docker-compose up -d
    ```

3.  **Build and Run:**
    The services are managed through the `docker-compose.yml` file, ensuring that the necessary infrastructure for concurrent processes, data streaming (Kafka), and resource caching is initialized and running.

    ```bash
    docker-compose run <service_name>
    ```

For detailed runtime and deployment strategies, refer to the source code and official project documentation.